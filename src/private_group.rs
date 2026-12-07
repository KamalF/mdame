//! The user private group of the current account: a group of the same
//! name, with no other account in it, as Debian and Ubuntu make for each
//! account. With a umask of 002, which `pam_umask` sets for such an account,
//! `mkdir` makes folders that this group can write in. Only the account
//! itself is in the group, so the checks of `safe_path` take such a folder
//! as one that only the account can write in, as Debian's OpenSSH does for
//! StrictModes.

use std::fs;

/// Whether `gid` is the user private group of the current account. False if
/// /etc/passwd or /etc/group does not say so, such as for an account that
/// only LDAP knows: the check then stays strict.
pub fn is_private_group(gid: u32) -> bool {
    let (Ok(passwd), Ok(group)) = (
        fs::read_to_string("/etc/passwd"),
        fs::read_to_string("/etc/group"),
    ) else {
        return false;
    };
    let uid = rustix::process::getuid().as_raw();
    let primary = rustix::process::getgid().as_raw();
    is_private(&passwd, &group, uid, primary, gid)
}

/// The name of the group `gid` in /etc/group, or its number if it is not
/// there.
pub fn group_name(gid: u32) -> String {
    fs::read_to_string("/etc/group")
        .ok()
        .and_then(|group| first(&group, gid).map(|(name, _)| name.to_owned()))
        .unwrap_or_else(|| gid.to_string())
}

/// Whether `gid` is the user private group of the account `uid`, whose
/// primary group is `primary`, after `passwd` and `group`, the contents of
/// /etc/passwd and /etc/group. `gid` must be `primary`, its group must have
/// the name of the account, and no other account may be in it: neither in
/// its list of members, nor as an account whose primary group it is.
fn is_private(passwd: &str, group: &str, uid: u32, primary: u32, gid: u32) -> bool {
    let (Some((name, _)), Some((group_name, members))) = (first(passwd, uid), first(group, gid))
    else {
        return false;
    };
    let only_the_account = |member: &str| member.is_empty() || member == name;
    let shared =
        entries(passwd).any(|(_, other, other_gid)| other != uid && other_gid.parse() == Ok(gid));
    gid == primary
        && group_name == name
        && members.split(',').map(str::trim).all(only_the_account)
        && !shared
}

/// The name and the fourth field of the first line of `file` whose id is
/// `id`: the first match wins, as for getpwuid and getgrgid.
fn first(file: &str, id: u32) -> Option<(&str, &str)> {
    entries(file)
        .find(|&(_, line_id, _)| line_id == id)
        .map(|(name, _, fourth)| (name, fourth))
}

/// The name, the id and the fourth field of each line of `file`, in the
/// format of /etc/passwd and /etc/group: `name:x:id:fourth:…`. As in glibc,
/// blank lines, comments and lines that do not parse are skipped.
fn entries(file: &str) -> impl Iterator<Item = (&str, u32, &str)> {
    file.lines().filter_map(|line| {
        let line = line.trim_start();
        if line.starts_with('#') {
            return None;
        }
        let mut fields = line.split(':');
        let name = fields.next().filter(|name| !name.is_empty())?;
        let id = fields.nth(1)?.parse().ok()?;
        Some((name, id, fields.next()?))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSWD: &str = "root:x:0:0:root:/root:/bin/bash\n\
        kamal:x:1000:1000:Kamal:/home/kamal:/usr/bin/fish\n\
        bob:x:1001:1001::/home/bob:/bin/sh\n";

    fn private(passwd: &str, group: &str, gid: u32) -> bool {
        is_private(passwd, group, 1000, 1000, gid)
    }

    #[test]
    fn a_group_of_the_name_of_the_account_with_no_other_member_is_private() {
        for members in ["", "kamal", " kamal ", "kamal,"] {
            let group = format!("root:x:0:\nkamal:x:1000:{members}\n");
            assert!(private(PASSWD, &group, 1000), "{members:?}");
        }
    }

    #[test]
    fn a_group_with_another_member_is_not_private() {
        for members in ["bob", "kamal,bob", "bob,kamal"] {
            let group = format!("kamal:x:1000:{members}\n");
            assert!(!private(PASSWD, &group, 1000), "{members:?}");
        }
        let shares_it = format!("{PASSWD}carol:x:1002:1000::/home/carol:/bin/sh\n");
        assert!(!private(&shares_it, "kamal:x:1000:\n", 1000));
    }

    #[test]
    fn a_group_whose_name_differs_is_not_private() {
        for group in ["users:x:1000:\n", "Kamal:x:1000:\n", "kamal2:x:1000:\n"] {
            assert!(!private(PASSWD, group, 1000), "{group:?}");
        }
    }

    #[test]
    fn only_the_primary_group_may_be_private() {
        let group = "kamal:x:1000:\nkamal:x:2000:\n";
        assert!(!private(PASSWD, group, 2000));
        assert!(!is_private(PASSWD, group, 1000, 2000, 1000));
    }

    #[test]
    fn a_missing_line_leaves_the_rule_strict() {
        let group = "kamal:x:1000:\n";
        assert!(!private("root:x:0:0:root:/root:/bin/bash\n", group, 1000));
        assert!(!private(PASSWD, "root:x:0:\n", 1000));
        assert!(!private("", "", 1000));
    }

    #[test]
    fn a_malformed_line_is_skipped() {
        let malformed = [
            "kamal:x:1000",
            "kamal:x:one:",
            ":x:1000:",
            "# kamal:x:1000:",
            "kamal:x::",
        ];
        for line in malformed {
            let group = format!("{line}\n");
            assert!(!private(PASSWD, &group, 1000), "{line:?}");
            let group = format!("{line}\n\n  kamal:x:1000:\n");
            assert!(private(PASSWD, &group, 1000), "{line:?}");
        }
        let passwd = "kamal:x:1000\nkamal:x:1000:1000::/home/kamal:/bin/sh\n";
        assert!(private(passwd, "kamal:x:1000:\n", 1000));
        let passwd = "kamal:x:1000:1000::/home/kamal:/bin/sh\nbob:x:1001:x::/:/bin/sh\n";
        assert!(private(passwd, "kamal:x:1000:\n", 1000));
    }

    #[test]
    fn the_first_line_of_an_id_wins() {
        let group = "users:x:1000:\nkamal:x:1000:\n";
        assert!(!private(PASSWD, group, 1000));
        let passwd = "toor:x:1000:1000::/:/bin/sh\nkamal:x:1000:1000::/:/bin/sh\n";
        assert!(!private(passwd, "kamal:x:1000:\n", 1000));
    }
}

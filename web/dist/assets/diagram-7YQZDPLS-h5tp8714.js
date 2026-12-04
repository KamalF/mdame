import{re}from"./main-jqbt01wf.js";import{e,n,Be,Q,O,B,x,k,T,S,E,R,_,W,G}from"./main-h158t1p0.js";import{oe}from"./main-nbsch8cs.js";var v={showLegend:!0,ticks:5,max:null,min:0,graticule:"circle"},b=32,A={axes:[],curves:[],options:v},h=structuredClone(A),V=Q.radar,H=e(()=>G({...V,...O().radar}),"getConfig"),M=e(()=>h.axes,"getAxes"),j=e(()=>h.curves,"getCurves"),U=e(()=>h.options,"getOptions"),X=e((r)=>{h.axes=r.map((t)=>({name:t.name,label:t.label??t.name}))},"setAxes"),K=e((r)=>{h.curves=r.map((t)=>({name:t.name,label:t.label??t.name,entries:N(t.entries)}))},"setCurves"),N=e((r)=>{if(r[0].axis==null)return r.map((a)=>a.value);let t=M();if(t.length===0)throw Error("Axes must be populated before curves for reference entries");return t.map((a)=>{let s=r.find((o)=>o.axis?.$refText===a.name);if(s===void 0)throw Error("Missing entry for axis "+a.label);return s.value})},"computeCurveEntries"),Y=e((r)=>{let t=r.reduce((a,s)=>(a[s.name]=s,a),{});if(h.options={showLegend:t.showLegend?.value??v.showLegend,ticks:t.ticks?.value??v.ticks,max:t.max?.value??v.max,min:t.min?.value??v.min,graticule:t.graticule?.value??v.graticule},h.options.ticks>b)n.warn(`Radar diagram ticks (${h.options.ticks}) exceeds maximum allowed (${b}). Using ${b} instead.`),h.options.ticks=b},"setOptions"),Z=e(()=>{x(),h=structuredClone(A)},"clear"),w={getAxes:M,getCurves:j,getOptions:U,setAxes:X,setCurves:K,setOptions:Y,getConfig:H,clear:Z,setAccTitle:k,getAccTitle:T,setDiagramTitle:R,getDiagramTitle:_,getAccDescription:E,setAccDescription:S},q=e((r)=>{re(r,w);let{axes:t,curves:a,options:s}=r;w.setAxes(t),w.setCurves(a),w.setOptions(s)},"populate"),J={parse:e(async(r)=>{let t=await oe("radar",r);n.debug(t),q(t)},"parse")},tt=e((r,t,a,s)=>{let o=s.db,c=o.getAxes(),d=o.getCurves(),i=o.getOptions(),l=o.getConfig(),u=o.getDiagramTitle(),m=W(t),p=et(m,l),g=i.max??Math.max(...d.map((C)=>Math.max(...C.entries))),f=i.min,y=Math.min(l.width,l.height)/2;at(p,c,y,i.ticks,i.graticule),rt(p,c,y,l),L(p,c,d,f,g,i.graticule,l),D(p,d,i.showLegend,l),p.append("text").attr("class","radarTitle").text(u).attr("x",0).attr("y",-l.height/2-l.marginTop)},"draw"),et=e((r,t)=>{let a=t.width+t.marginLeft+t.marginRight,s=t.height+t.marginTop+t.marginBottom,o={x:t.marginLeft+t.width/2,y:t.marginTop+t.height/2};return B(r,s,a,t.useMaxWidth??!0),r.attr("viewBox",`0 0 ${a} ${s}`).attr("overflow","visible"),r.append("g").attr("transform",`translate(${o.x}, ${o.y})`)},"drawFrame"),at=e((r,t,a,s,o)=>{if(o==="circle")for(let c=0;c<s;c++){let d=a*(c+1)/s;r.append("circle").attr("r",d).attr("class","radarGraticule")}else if(o==="polygon"){let c=t.length;for(let d=0;d<s;d++){let i=a*(d+1)/s,l=t.map((u,m)=>{let p=2*m*Math.PI/c-Math.PI/2,g=i*Math.cos(p),f=i*Math.sin(p);return`${g},${f}`}).join(" ");r.append("polygon").attr("points",l).attr("class","radarGraticule")}}},"drawGraticule"),rt=e((r,t,a,s)=>{let o=t.length;for(let c=0;c<o;c++){let d=t[c].label,i=2*c*Math.PI/o-Math.PI/2,l=Math.cos(i),u=Math.sin(i);r.append("line").attr("x1",0).attr("y1",0).attr("x2",a*s.axisScaleFactor*l).attr("y2",a*s.axisScaleFactor*u).attr("class","radarAxisLine");let m=l>0.01?"start":l<-0.01?"end":"middle",p=u>0.01?"hanging":u<-0.01?"auto":"central",g=4;r.append("text").text(d).attr("x",a*s.axisLabelFactor*l+g*l).attr("y",a*s.axisLabelFactor*u+g*u).attr("text-anchor",m).attr("dominant-baseline",p).attr("class","radarAxisLabel")}},"drawAxes");function L(r,t,a,s,o,c,d){let i=t.length,l=Math.min(d.width,d.height)/2;a.forEach((u,m)=>{if(u.entries.length!==i)return;let p=u.entries.map((g,f)=>{let y=2*Math.PI*f/i-Math.PI/2,C=I(g,s,o,l),P=C*Math.cos(y),z=C*Math.sin(y);return{x:P,y:z}});if(c==="circle")r.append("path").attr("d",F(p,d.curveTension)).attr("class",`radarCurve-${m}`);else if(c==="polygon")r.append("polygon").attr("points",p.map((g)=>`${g.x},${g.y}`).join(" ")).attr("class",`radarCurve-${m}`)})}e(L,"drawCurves");function I(r,t,a,s){let o=Math.min(Math.max(r,t),a);return s*(o-t)/(a-t)}e(I,"relativeRadius");function F(r,t){let a=r.length,s=`M${r[0].x},${r[0].y}`;for(let o=0;o<a;o++){let c=r[(o-1+a)%a],d=r[o],i=r[(o+1)%a],l=r[(o+2)%a],u={x:d.x+(i.x-c.x)*t,y:d.y+(i.y-c.y)*t},m={x:i.x-(l.x-d.x)*t,y:i.y-(l.y-d.y)*t};s+=` C${u.x},${u.y} ${m.x},${m.y} ${i.x},${i.y}`}return`${s} Z`}e(F,"closedRoundCurve");function D(r,t,a,s){if(!a)return;let o=(s.width/2+s.marginRight)*3/4,c=-(s.height/2+s.marginTop)*3/4,d=20;t.forEach((i,l)=>{let u=r.append("g").attr("transform",`translate(${o}, ${c+l*d})`);u.append("rect").attr("width",12).attr("height",12).attr("class",`radarLegendBox-${l}`),u.append("text").attr("x",16).attr("y",0).attr("class","radarLegendText").text(i.label)})}e(D,"drawLegend");var nt={draw:tt},st=e((r,t)=>{let a="";for(let s=0;s<r.THEME_COLOR_LIMIT;s++){let o=r[`cScale${s}`];a+=`
		.radarCurve-${s} {
			color: ${o};
			fill: ${o};
			fill-opacity: ${t.curveOpacity};
			stroke: ${o};
			stroke-width: ${t.curveStrokeWidth};
		}
		.radarLegendBox-${s} {
			fill: ${o};
			fill-opacity: ${t.curveOpacity};
			stroke: ${o};
		}
		`}return a},"genIndexStyles"),ot=e((r)=>{let t=Be(),a=O(),s=G(t,a.themeVariables),o=G(s.radar,r);return{themeVariables:s,radarOptions:o}},"buildRadarStyleOptions"),it=e(({radar:r}={})=>{let{themeVariables:t,radarOptions:a}=ot(r);return`
	.radarTitle {
		font-size: ${t.fontSize};
		color: ${t.titleColor};
		dominant-baseline: hanging;
		text-anchor: middle;
	}
	.radarAxisLine {
		stroke: ${a.axisColor};
		stroke-width: ${a.axisStrokeWidth};
	}
	.radarAxisLabel {
		font-size: ${a.axisLabelFontSize}px;
		color: ${a.axisColor};
	}
	.radarGraticule {
		fill: ${a.graticuleColor};
		fill-opacity: ${a.graticuleOpacity};
		stroke: ${a.graticuleColor};
		stroke-width: ${a.graticuleStrokeWidth};
	}
	.radarLegendText {
		text-anchor: start;
		font-size: ${a.legendFontSize}px;
		dominant-baseline: hanging;
	}
	${st(t,a)}
	`},"styles"),xt={parser:J,db:w,renderer:nt,styles:it};export{xt as diagram};

// Run inside check-viewer.m using a fresh page at each width.
(() => {
  "use strict";
  const find = selector => document.querySelector(selector);
  const click = selector => find(selector).click();
  const now = Date.now();
  function check(ok, message) {
    if (!ok) throw new Error(message);
  }
  function host(id, load, name = "Twin") {
    const points = [];
    for (let t = 60000; t >= 0; t -= 500) {
      points.push([t, t === 24000 ? 83 : load, 50, 1024, null, 2000, 0, 15, 60, 10]);
    }
    return {
      id, name, chip:"Apple M4", state:"Live", guest:false, live:true, cores:10,
      memory:[12*1024**3, 24*1024**3], space:[1e11, 1e12],
      plot:{stamp:now, points, bursts:[[1, 24000, load]]},
      tasks:[{name:"Task"+load, cpu:load, ram:10000, host:null}], containers:null
    };
  }
  function data(...peers) {
    const swarm = host(0, 15, "Swarm");
    swarm.tasks = [{name:"Top", cpu:13.4, ram:20000, host:1}];
    return {
      interval:500, scope:"swarm", paused:false, coverage:[3,3,3,3,3],
      gap_ms:7500, tab:"swarm", hosts:[host(0, 10, "This Mac"), ...peers], swarm, process_hosts:3
    };
  }
  // A server response always gives the renderer a new set of objects.
  const show = snapshot => inspector.update(JSON.parse(JSON.stringify(snapshot)));
  function touch(fraction, dx, dy, type="pointerdown") {
    const canvas = find(".cpu canvas"), r = canvas.getBoundingClientRect();
    check(r.width > 4 && r.height > 5, "missing chart geometry");
    canvas.dispatchEvent(new PointerEvent(type, {
      pointerType:"touch", pointerId:5, clientX:r.x+2+(r.width-4)*fraction+dx, clientY:r.y+dy(r.height)
    }));
  }

  check(innerWidth === window.expectedWidth, "unexpected viewport");
  show(data(host(7, 21, "Zeta"), host(9, 39, "alpha")));
  const ranked=find("#ranking button");
  const peer=find('#rows button[data-host="1"]');
  const changed=data(host(8,23,"alpha"), host(7,21,"Zeta"));
  changed.swarm.tasks[0].host=2;
  show(changed);
  check(!peer.isConnected || peer.dataset.host==="2", "same host after reorder");
  changed.swarm.tasks[0].host=1;
  show(changed);
  check(!ranked.isConnected, "changed rank releases a pressed row");
  ranked.click();
  check(find("#back").hidden, "removed rank cannot open a replacement host");
  const replacement=find('#rows button[data-host="1"]');
  show(data(host(6,23,"alpha"),host(7,21,"Zeta")));
  check(!replacement.isConnected, "same name and slot with a different identity");
  replacement.click();
  check(find("#back").hidden, "removed host cannot open a replacement host");
  const promptTop=find("#prompts").getBoundingClientRect().top;
  const tabsTop=find("#tabs").getBoundingClientRect().top;
  const long=data(host(7,21,"Zeta"),host(9,39,"alpha"));
  long.swarm.tasks[0].name="Long task ".repeat(24);
  show(long);
  click('[data-answer="apps"]');
  check(find("#speech").textContent.includes("Long task"),"long reply");
  check(find("#prompts").getBoundingClientRect().top===promptTop &&
    find("#tabs").getBoundingClientRect().top===tabsTop, "long replies preserve action targets");
  click('[data-answer="recap"]');
  show(data(host(7, 21, "Zeta"), host(9, 39, "alpha")));
  const order = [...document.querySelectorAll("#rows button")].map(b=>b.dataset.host);
  check(order.join() === "0,2,1", "sort by name with This Mac first");
  click('#rows button[data-host="2"]');
  check(find("#rows").textContent.includes("Task39"), "sorted row opens its own detail");
  click("#back");
  click('[data-tab="processes"]');
  click("#rows button");
  check(find("#rows").textContent.includes("Task21"), "process links retain the source host");

  const a = host(7, 21), b = host(9, 39), c = host(11, 44);
  show(data(a, b));
  const model = {canvas:find(".cpu canvas"), cols:[1]};
  const box = MacResCharts.prepare(model, a.plot, a.plot.points, 60, 7500);
  MacResCharts.paint(model, box, 5000, 1, null, false, ()=>"83.0%");
  const movingX = box.x(24000)+box.x(0)-box.x(5000);
  check(box.label && Math.abs(box.label.px-movingX)<.01, "peak follows the moving trace");
  check(MacResCharts.burstAt(box, movingX+12, box.label.top+8, true)===24000,
    "moving label selects a measured sample");
  show(data(a, b));
  // Tap beside the peak and then on its label. This is intentionally
  // several sample widths away from the exact time on a narrow phone.
  const peakY = h => h-2-(h-5)*0.83;
  touch(.6, 6, peakY);
  check(find("#speech").textContent.includes("83.0%"), "touch radius");
  touch(.6, 10, peakY, "pointermove");
  check(find("#speech").textContent.includes("83.0%"), "a tap survives small movements");
  touch(.6, 23, peakY, "pointermove");
  check(!find("#speech").textContent.includes("83.0%"), "drag leaves marker");
  touch(.6, 23, peakY, "pointerup");
  click("#resume");
  const labelY = h=>peakY(h)+(peakY(h)>24 ? -15 : 13);
  touch(.6, 15, labelY);
  touch(.6, 16, labelY, "pointermove");
  touch(.6, 16, labelY, "pointerup");
  check(find("#speech").textContent.includes("jumped"), "label selects the actual burst");
  show(data(b, a));
  check(find("#rows").textContent.includes("Task21") && !find("#resume").hidden, "same name, new slot");
  show(data(b, c));
  check(find("#back").hidden && find("#resume").hidden && !find("#inspect").textContent.includes("Task21"),
    "removed detail cleared");
  click('#rows button[data-host="1"]');
  const missing = host(9, 39);
  missing.plot.points = missing.plot.points.filter(row=>row[0]>43000 || row[0]<18000);
  show(data(missing, c));
  touch(.5, 0, h=>h/2);
  check(find("#speech").textContent.includes("no reading") && find(".cpu .values b").textContent==="—",
    "a gap is not interpolated");
  click("#resume");
  const offline = {...b, state:"Delayed", live:false, tasks:[], cores:null, memory:null};
  show(data(offline, c));
  check(find(".cpu .values b").textContent==="—" && !find("#rows").textContent.includes("Task39"),
    "a delayed host hides its old readings");
  click('[data-tab="containers"]');
  check(find("#rows").textContent.includes("No container data"), "container opt-in");
  click("#back");

  const partial = data(b, c, {...offline, id:15});
  partial.coverage = [3,3,3,3,4];
  partial.process_hosts = 2;
  partial.hosts[0].cores = 1.004;
  show(partial);
  check(find("#reporters").textContent==="2/4 hosts", "expected process coverage");
  click('[data-answer="apps"]');
  check(find("#speech").textContent.includes("2 of 4 hosts"), "Byte coverage");
  click('[data-scope="local"]');
  check(find(".cpu small").textContent==="1 core", "rounded core count");
  check(find(".heat small").textContent==="CPU 10.0 W", "CPU power label");
  for (const temp of [null, 53, 50.1, 49.8, 102]) {
    partial.hosts[0].plot.points.forEach(row=>row[8]=temp);
    show(partial);
    check(find(".heat .axis span:nth-child(2)").textContent===(temp===102?"0–110°C":"0–100°C"),
      "temperature scale for "+temp);
  }
  find(".cpu canvas").dispatchEvent(new KeyboardEvent("keydown",{key:"ArrowLeft"}));
  for (let i=0; i<6; i++) {
    partial.hosts[0].plot.stamp += 2;
    show(partial);
    check(!find("#resume").hidden, "small clock corrections keep the sample pinned");
  }
  click("#resume");
  show({...partial, paused:true});
  check([...document.querySelectorAll("#prompts button")].every(b=>b.disabled), "paused questions");

  // Replay compares absolute sample times, even when hosts report at
  // different times. Guests and missing values cannot become leaders.
  const offset=host(10,31,"Offset"), hole=host(11,44,"Hole");
  const guest={...host(12,99,"Guest"),guest:true};
  const late={...host(13,26,"Late"),live:false};
  offset.plot.stamp-=5000;
  late.plot.stamp-=8000;
  hole.plot.points=hole.plot.points.filter(p=>p[0]<18000 || p[0]>43000);
  const history=data(offset,guest,late,hole);
  history.hosts[0].plot.points.forEach(p=>p[4]=0);
  show(history);
  check(find("#replayToggle").hidden, "Replay is a Swarm view");
  click('[data-scope="swarm"]');
  click("#replayToggle");
  const slider=find("#playhead");
  const values=()=>[...document.querySelectorAll("#tracks output")].map(n=>n.textContent).join(",");
  check(find("#cards").hidden && find("#list").hidden && find("#leaders").hidden &&
    !find("#replay").hidden && slider.max==="600", "five-minute Replay replaces live tables");
  check(find("main").scrollWidth<=innerWidth, "Replay fits without horizontal scroll");
  check(values()==="10.0%,44.0%,—,—" && !find("#tracks").textContent.includes("Guest"),
    "old readings stop at their last sample and guests are excluded");
  click('[data-range="60"]');
  const track=find("#tracks canvas"), rect=track.getBoundingClientRect();
  track.dispatchEvent(new PointerEvent("pointerdown",{
    pointerType:"touch", clientX:rect.left+2+(rect.width-4)*31/60
  }));
  check(values()==="10.0%,—,26.0%,83.0%" && find("#speech").textContent.includes("3 of 4"),
    "Replay touch at a fixed instant aligns clocks and preserves gaps");
  const selected=find("#replayTime").textContent;
  history.hosts[0].plot.stamp+=500;
  show(history);
  check(find("#replayTime").textContent===selected && values().endsWith("83.0%"), "Replay time stays pinned");
  click('[data-metric="disk"]');
  check(values().endsWith(",—") && values().startsWith("1.0 KiB/s"), "disk needs both read and write");
  click('[data-metric="network"]');
  check(values().startsWith("2.0 KiB/s"), "network adds up and down");
  click('[data-metric="memory"]');
  check(values()==="50.0%,—,50.0%,50.0%", "Replay RAM coverage");
  slider.value="0"; slider.dispatchEvent(new Event("input"));
  check(!find("#latest").disabled && find("#replayTime").textContent!==selected,"slider moves Replay");
  click("#latest");
  check(find("#latest").disabled, "Latest follows the newest sample");
  show(data(hole));
  check(!find("#tracks").textContent.includes("Offset") && find("#tracks").children.length===2,
    "removed hosts leave Replay");
  const recovering=host(14,65);
  recovering.plot.points=recovering.plot.points.filter(p=>p[0]===0 || p[0]>22000);
  recovering.plot.stamp-=200;
  show(data(recovering));
  click('[data-metric="cpu"]');
  check(values()==="10.0%,65.0%", "a fresh sample after an outage appears across clock offsets");
  click('[data-range="300"]');
  slider.value="0"; slider.dispatchEvent(new Event("input"));
  check(values()==="—,—" && find("#speech").textContent.includes("No readings"),
    "Replay leaves the time before collection blank");
  window.dispatchEvent(new KeyboardEvent("keydown",{key:"Escape"}));
  check(find("#replay").hidden && !find("#cards").hidden && !find("#list").hidden &&
    !find("#tracks").children.length, "Escape returns to Swarm");
  click('[data-scope="local"]');
  click('[data-range="60"]');
  const canvas=find(".cpu canvas"), chart={canvas,cols:[1]};
  const themed=data(host(7, 21));
  let previous;
  for (const [theme, name, accent] of [
    ["expanse","Vega","#62dfff"],["winamp","Riff","#71ff40"],
    ["macos","Mica","#005cc5"],["terminal","Dash","#83e5b2"],["night","Byte","#59efb4"]
  ]) {
    show({...themed,theme});
    check(find("#guide").textContent.toLowerCase()===name.toLowerCase(), theme+" uses its guide");
    check(find(".scene").getAttribute("aria-label")===name, theme+" labels its portrait");
    check(getComputedStyle(find(".scene")).backgroundImage.includes(name.toLowerCase()+".png"),theme+" portrait");
    const family=getComputedStyle(find(".heading b")).fontFamily;
    check(family.includes(theme==="night"?"Jersey":theme==="macos"?"system-ui":"monospace"),
      theme+" chart typeface");
    check(canvas===find(".cpu canvas"), "theme preserves the chart");
    check(find("main").scrollWidth<=innerWidth,theme+" dashboard fits the viewport");
    const next=MacResCharts.prepare(chart, a.plot, a.plot.points, 60, 7500);
    check(next && next!==previous && chart.paint.colors[0]===accent,theme+" invalidates chart colors");
    check(!!next.bitmap===(theme==="winamp" || theme==="terminal"),theme+" selects its chart renderer");
    previous=next;
  }
  show({...themed,theme:"winamp"});
  touch(.6,6,peakY);
  check(find("#speech").textContent.includes("hit a high of 83.0%"),"Riff inspects the exact CPU peak");
  click("#resume");
  const unlabelled=data(host(7,21));
  for (const h of [...unlabelled.hosts,unlabelled.swarm]) h.plot.bursts=[];
  show({...unlabelled,theme:"winamp"});
  touch(1-24250/60000,0,peakY);
  touch(1-24250/60000,6,h=>peakY(h)+3,"pointermove");
  check(find(".cpu .values b").textContent==="83.0%","small finger movements stay on an LED peak");
  touch(1-24250/60000,18,peakY,"pointermove");
  check(find(".cpu .values b").textContent!=="83.0%","a deliberate drag leaves the peak");
  touch(1-24250/60000,18,peakY,"pointerup");
  click("#resume");
  show({...themed,theme:"winamp"});
  click('[data-range="30"]');
  click(".network .heading");
  find(".network canvas").dispatchEvent(new KeyboardEvent("keydown",{key:"ArrowLeft"}));
  check(find(".network .axis span").textContent==="−30s" && find("#speech").textContent.includes("Upload 0 B/s"),
    "expanded 30-second meters keep their axis and keyboard readings");
  click("#resume");
  click(".network .heading");
  click('[data-range="60"]');
  function meter(cols,points,bursts=[],sharedMax) {
    const key=cols.length===2?"network":({8:"heat",7:"gpu",2:"memory"}[cols[0]]||"cpu");
    const model={canvas:find("."+key+" canvas"),cols};
    const plot={points,stamp:now,bursts,sharedMax};
    const box=MacResCharts.prepare(model,plot,points,60,7500);
    check(MacResCharts.prepare(model,plot,points,60,7500)===box,"reuse the plot when inspecting");
    MacResCharts.paint(model,box,0,0,null,false,()=>"Peak");
    return box;
  }
  // Inspect the actual rendered colors. A narrow band includes one LED
  // even when the target timestamp falls on a gap between columns.
  function brightest(box,age,py,channel) {
    const {ctx,x,w,h}=box, sx=ctx.canvas.width/w, sy=ctx.canvas.height/h;
    const pixels=ctx.getImageData(Math.floor((x(age)-3)*sx),Math.floor((py-3)*sy),
      Math.ceil(6*sx),Math.ceil(6*sy)).data;
    let high=0;
    for (let i=channel;i<pixels.length;i+=4) high=Math.max(high,pixels[i]);
    return high;
  }
  const sparse=meter([1],[[60000,10],[55000,10],[50000,90],[45000,null],[40000,0],[5000,null],[0,60]]);
  check(brightest(sparse,52500,sparse.y(90),1)>200 &&
    brightest(sparse,52500,sparse.y(10),1)<150,"bright peak and darker base across a measured interval");
  check(brightest(sparse,30000,sparse.y(0),1)<60 && brightest(sparse,42500,sparse.y(0),1)>200,
    "a sampling gap is dark and measured zero has a cap");
  const spike=meter([1],[[30500,10],[30000,90],[29500,10]]);
  check(MacResCharts.capAt(spike,spike.x(30250),spike.y(90))===30000 &&
    MacResCharts.capAt(spike,spike.x(30250),spike.y(10))===undefined,
    "a brief cap selects its own reading and leaves horizontal scrubbing intact");
  const temp=new Array(9).fill(null);
  temp[0]=30000; temp[8]=70;
  const gauge=meter([8],[[35000],temp,[25000]]);
  check(brightest(gauge,30000,gauge.y(70),1)>200 && brightest(gauge,30000,gauge.y(15),1)<60,
    "an isolated temperature reading contributes a cap without filling adjacent holes");
  const pair=meter([5,6],a.plot.points.map(row=>[row[0],0,0,0,0,4000,8000]));
  check(pair.mirrored && pair.y(4000,5)<pair.h/2 && pair.y(8000,6)>pair.h/2 &&
    brightest(pair,30000,pair.y(4000,5),1)>200 && brightest(pair,30000,pair.y(8000,6),0)>200,
    "receive and send have distinct peak ticks on opposite sides of zero");
  const write=meter([3,4],a.plot.points.map(row=>[row[0],0,0,300,700]),[[4,24000,100]]);
  check(write.label.py>write.h/2 && MacResCharts.burstAt(write,write.label.left+5,write.label.top+5,true)===24000,
    "a write burst is selectable on the lower meter");
  check(!meter([1,2],a.plot.points).bitmap && !meter([1],a.plot.points,[],100).bitmap,
    "overlaid series and cross-host Replay retain curves");
  const terminal={...themed,theme:"terminal"};
  show(terminal);
  const pose=()=>find(".scene").dataset.pose;
  check(pose()==="0" && find("#topic").textContent==="Shell guide" &&
    find('[data-answer="recap"]').textContent==="Status" && find("#speech").textContent.startsWith("Status · "),
    "Dash uses the shell guide status report");
  check(getComputedStyle(find(".scene")).imageRendering==="pixelated" &&
    getComputedStyle(find("header strong"),"::before").content.includes(">_"),"Terminal art and prompt");
  for (const selector of ["#byte","#prompts","#scope","#range","#tabs","#speech"]) {
    const el=find(selector);
    check(el.scrollWidth<=el.clientWidth+1,"Terminal content fits "+selector);
  }
  touch(.6,6,peakY);
  check(pose()==="3" && find("#speech").textContent.includes("CPU burst · 83.0%"),"Dash inspects a measured peak");
  check(getComputedStyle(find(".cpu .values b")).color==="rgb(255, 144, 127)","Terminal peak readout matches its load band");
  click("#resume");
  touch(.2,0,h=>h/2);
  check(pose()==="1" && find(".cpu .values b").textContent==="10.0%","ordinary Terminal scrub");
  check(getComputedStyle(find(".cpu .values b")).color==="rgb(131, 229, 178)","Terminal scrub restores the low load color");
  click("#resume");
  show({...terminal,paused:true});
  check(pose()==="4","Dash pauses");
  show({...terminal,hosts:[{...terminal.hosts[0],plot:{stamp:now,points:[],bursts:[]}}]});
  check(pose()==="2" && find("#speech").textContent.includes("Waiting"),"Dash waits for a sample");
  show(terminal);
  function colorAt(box,age,level) {
    const {ctx,w,h,x,y}=box;
    const pixel=ctx.getImageData(Math.floor(x(age)*ctx.canvas.width/w),Math.floor(y(level)*ctx.canvas.height/h),1,1).data;
    return [...pixel.slice(0,3)].map(v=>v.toString(16).padStart(2,"0")).join("");
  }
  const blocks=meter([1],[[60000,33],[55000,33],[50000,33],[45000,50],[40000,50],[35000,66.8],[30000,66.8],[0,10]]);
  check(colorAt(blocks,52500,10)==="83e5b2" && colorAt(blocks,42500,10)==="ffcf82" &&
    colorAt(blocks,32500,10)==="ff907f" && colorAt(blocks,15000,10)==="101218",
    "Terminal load colors and real outage");
  const quiet=meter([7],a.plot.points);
  check(quiet.max===20 && colorAt(quiet,10000,10)==="83e5b2" &&
    MacResCharts.capAt(quiet,quiet.x(10000),quiet.y(15))===undefined,
    "quiet GPU uses actual load thresholds and no false peak target");
  const brief=meter([1],[[34000,10],[30050,10],[30000,90],[26000,10]]);
  check(brightest(brief,30025,brief.y(90),0)>230 &&
    MacResCharts.capAt(brief,brief.x(30025),brief.y(90))===30000,
    "a short spike retains a thin tick and its measured timestamp");
  const memory=meter([2],a.plot.points);
  check(colorAt(memory,20000,20)==="7dbaff","RAM retains its own color");
  const duplex=meter([5,6],a.plot.points.map(row=>[row[0],0,0,0,0,4000,8000]));
  check(duplex.mirrored && brightest(duplex,30000,duplex.y(2000,5),1)>200 &&
    brightest(duplex,30000,duplex.y(4000,6),0)>200,"Terminal I/O mirrors both directions");
  check(!meter([1,2],a.plot.points).bitmap && !meter([1],a.plot.points,[],100).bitmap,
    "Terminal preserves overlaid and Replay curves");
  click('[data-scope="swarm"]');
  check(find("main").scrollWidth<=innerWidth,"Terminal Swarm fits the viewport");
  click("#replayToggle");
  check(!find("#replay").hidden && values()==="10.0%,21.0%" && find("main").scrollWidth<=innerWidth,
    "Terminal Replay keeps host readings and fits the viewport");
  click("#replayToggle");
  click('[data-scope="local"]');
  show({...themed,theme:"unrecognized"});
  check(document.documentElement.dataset.theme==="night", "unknown themes fall back to Night Pixel");
  click('[data-scope="swarm"]');
  click("#replayToggle");
  inspector.clear();
  check(!find("canvas") && !find("#rows").textContent && !find("#ranking").textContent &&
    !find("#headline").title && !find("#tracks").textContent && !find("#replayTime").textContent &&
    !slider.hasAttribute("aria-valuetext"), "private mode clears the dashboard");
  return "pass";
})()

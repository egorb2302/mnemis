(() => {
  const $ = s => document.querySelector(s)
  const all = s => [...document.querySelectorAll(s)]
  const reduced = matchMedia('(prefers-reduced-motion: reduce)')
  const mobile = matchMedia('(max-width:680px)')
  const clamp = (x, a, b) => Math.max(a, Math.min(b, x))
  const lerp = (a,b,t) => a+(b-a)*t
  const dark = () => document.documentElement.dataset.theme === 'dark'
  const plot = $('[data-hero-plot]')
  const marker = $('.marker')
  const header = $('header')
  const menu = $('#mobile-menu')
  const burger = $('#burger')
  const steps = all('.steps article')
  const shots = all('.shots a')
  const walk = $('.walk')
  const stage = $('.stage')
  const laptop = $('.laptop')
  const heroTime=$('[data-hero-time]'), heroRunning=$('[data-hero-running]'), heroLoad=$('#load')
  const UNIT = new Path2D()
  UNIT.rect(0, 0, 1, 1)
  let previousAngle, previousStep=-1, markerWidth=0, markerSolid=false
  let quality=1, lastFrameStamp=0, gapSum=0, gapCount=0, qualityCooldown=0
  const MIN_QUALITY=.5
  function updateLaptop(){
    const rect=walk.getBoundingClientRect()
    const height=innerHeight
    if(rect.top>height || rect.bottom<0)return
    const compact=mobile.matches
    const pinned=stage.offsetHeight+scene.bar
    const start=compact?.72:.55
    const arrival=clamp((height*start-rect.top)/(height*(start-.08)),0,1)
    const exit=clamp((rect.bottom/height-(compact?.57:.70))/.36,0,1)
    const progress=reduced.matches?1:Math.min(arrival,exit)
    const open=progress*progress*(3-2*progress)
    const line=compact?pinned+(height-pinned)*.53:height*.54
    let current=0
    steps.forEach((s,i)=>{if(s.getBoundingClientRect().top<line)current=i})
    if(current!==previousStep){
      previousStep=current
      shots.forEach((a,i)=>{
        const show=i===current
        a.inert=!show
        a.classList.toggle('active',show)
        steps[i].classList.toggle('active',show)
      })
    }
    if(open===previousAngle)return
    laptop.inert=open<.18
    previousAngle=open
    const closed=1-open
    const style=laptop.style
    style.setProperty('--shift',(-68*closed)+'%')
    style.setProperty('--yaw',((exit<arrival?9:-9)*closed)+'deg')
    style.setProperty('--pitch',(77-22*closed)+'deg')
    style.setProperty('--lid',(-125*closed)+'deg')
  }
  const theme = $('select[data-appearance]')
  const modes = all('.themes button')
  function syncTheme() {
    for (const button of modes) {
      button.setAttribute('aria-pressed',String(button.dataset.mode === document.documentElement.dataset.appearance))
    }
  }
  for(const button of modes) button.onclick=()=>{
    theme.value=button.dataset.mode
    theme.dispatchEvent(new Event('change',{bubbles:true}))
  }
  document.addEventListener('appearancechange',syncTheme)
  syncTheme()
  function openMenu(open) {
    menu.inert = !open
    menu.classList.toggle('open', open)
    burger.setAttribute('aria-expanded', String(open))
  }
  burger.onclick = () => openMenu(menu.inert)
  menu.onclick = () => openMenu(false)
  document.addEventListener('keydown', e => {
    if (e.key === 'Escape' && !menu.inert) {
      openMenu(false)
      burger.focus()
    }
  })
  document.addEventListener('pointerdown', e => {
    if (!menu.contains(e.target) && !burger.contains(e.target)) openMenu(false)
  })
  for (const link of all('a[href^="#"]')) link.addEventListener('click', e => {
    if (e.ctrlKey || e.metaKey || e.shiftKey) return
    const target = $(link.hash)
    if (!target) return
    e.preventDefault()
    history.pushState(null, '', link.hash)
    target.tabIndex = -1
    target.focus({preventScroll:true})
    target.scrollIntoView({behavior:reduced.matches?'instant':'smooth'})
  })
  for (const btn of all('.btn')) btn.onpointerenter = e => {
    btn.style.setProperty('--origin', (e.clientX-btn.getBoundingClientRect().left)+'px')
  }
  for (const q of all('.faq-q')) {
    const panel = $('#'+q.getAttribute('aria-controls'))
    panel.inert = true
    q.onclick = () => {
      const open = !panel.classList.contains('open')
      panel.classList.toggle('open',open)
      panel.inert = !open
      q.setAttribute('aria-expanded',String(open))
    }
  }
  const snap = () => {
    $('[data-hero-note]').textContent = 'Snapshot captured in this demo · 120 s'
    if (!reduced.matches) $('#snap-key').animate([{transform:'scale(.94)'},{transform:'scale(1)'}],260)
  }
  $('#snap-key').onclick = snap
  addEventListener('keydown', e => {
    if (e.ctrlKey && e.altKey && e.key === 'F8') snap()
  })
  for (const btn of all('[data-copy]')) {
    let timer
    btn.onclick = async () => {
      const code = btn.previousElementSibling
      try {
        await navigator.clipboard.writeText(code.textContent)
        btn.textContent = 'Copied'
      } catch {
        const range = document.createRange()
        range.selectNodeContents(code)
        getSelection().removeAllRanges()
        getSelection().addRange(range)
        btn.textContent = 'Press Ctrl+C'
      }
      clearTimeout(timer)
      timer = setTimeout(()=>btn.textContent='Copy command',2000)
    }
  }

  function fit(canvas,scale=1) {
    const w = canvas.clientWidth, h = canvas.clientHeight
    const d = Math.min(2,devicePixelRatio,Math.sqrt(2950000*scale/Math.max(1,w*h)))
    canvas.width = Math.round(w*d)
    canvas.height = Math.round(h*d)
    const ctx = canvas.getContext('2d')
    ctx.setTransform(d,0,0,d,0,0)
    ctx.lineJoin='round'
    return {canvas,ctx,w,h,d}
  }
  function polygon(points) {
    const path = new Path2D()
    for (const [x,y] of points) path.lineTo(x,y)
    path.closePath()
    return path
  }
  function gradient(ctx,a,b,stops) {
    const g=ctx.createLinearGradient(...a,...b)
    for (const [t,c] of stops) g.addColorStop(t,c)
    return g
  }
  function gradient1(ctx,x0,y0,x1,y1,stops) {
    const g=ctx.createLinearGradient(x0,y0,x1,y1)
    for (const [t,c] of stops) g.addColorStop(t,c)
    return g
  }
  function makeHeroGradients(ctx) {
    ctx.save()
    ctx.setTransform(1,0,0,1,0,0)
    const face = (first,high) => [
      [0,first],[.075,'#fbf8ffae'],[.26,'#956bff34'],
      [.64,high?'#8f68fa24':'#7245ef42'],[.94,'#c7a8ff63'],[1,'#faf6ffca']
    ]
    const grads = {
      faceDayLow: gradient1(ctx,0,0,1,1,face('#592dec80',false)),
      faceDayHigh: gradient1(ctx,0,0,1,1,face('#592dec80',true)),
      faceNightLow: gradient1(ctx,0,0,1,1,face('#bfb0ffad',false)),
      faceNightHigh: gradient1(ctx,0,0,1,1,face('#bfb0ffad',true)),
      side: gradient1(ctx,1,0,0,0,[[0,'#5430fbc9'],[.39,'#9b79ff94'],[.85,'#5027e8d9'],[1,'#ffffffc0']])
    }
    ctx.restore()
    return grads
  }
  function plate(ctx,grads,a,b,height,thickness,selected,night,tilt,d) {
    const ax=a[0], ay=a[1], bx=b[0], by=b[1]
    const lx=bx-ax, ly=by-ay
    const ex=thickness, ey=thickness*.28
    const ink=night?'#bfacff':'#5022f9'
    // Face: local unit square mapped to a, b, top(b), top(a).
    ctx.setTransform(d*lx,d*ly,d*tilt,-d*height,d*ax,d*ay)
    if (selected) {
      ctx.fillStyle=ink
      ctx.fill(UNIT)
    } else {
      const high=Math.abs(lx)>Math.abs(ly)+1
      ctx.fillStyle=night?(high?grads.faceNightHigh:grads.faceNightLow):(high?grads.faceDayHigh:grads.faceDayLow)
      ctx.fill(UNIT)
    }
    // Side: a, top(a), edge(top(a)), edge(a).
    ctx.setTransform(d*tilt,-d*height,d*ex,d*ey,d*ax,d*ay)
    ctx.fillStyle=selected?ink:grads.side
    ctx.fill(UNIT)
    // Cap: top(a), top(b), edge(top(b)), edge(top(a)).
    ctx.setTransform(d*lx,d*ly,d*ex,d*ey,d*(ax+tilt),d*(ay-height))
    ctx.fillStyle=selected?'#855cff':'#d8caffd9'
    ctx.fill(UNIT)
    const cx=bx+tilt, cy=by-height, dx=ax+tilt, dy=ay-height
    const hx=ax+ex, hy=ay+ey, hdx=dx+ex, hdy=dy+ey, hcx=cx+ex, hcy=cy+ey
    ctx.setTransform(d,0,0,d,0,0)
    ctx.lineWidth=clamp(thickness*.22,.55,1.3)
    ctx.strokeStyle=night?'#b997ffbd':'#4e29efcc'
    ctx.beginPath()
    ctx.moveTo(ax,ay);ctx.lineTo(dx,dy);ctx.lineTo(hdx,hdy);ctx.lineTo(hx,hy);ctx.closePath()
    ctx.moveTo(dx,dy);ctx.lineTo(cx,cy);ctx.lineTo(hcx,hcy);ctx.lineTo(hdx,hdy);ctx.closePath()
    ctx.moveTo(bx,by);ctx.lineTo(cx,cy)
    ctx.stroke()
    ctx.strokeStyle='#ffffffed'
    ctx.beginPath()
    ctx.moveTo(hx,hy);ctx.lineTo(hdx,hdy);ctx.lineTo(hcx,hcy)
    ctx.stroke()
  }

  const names = ['studio.exe','node.exe','explorer.exe','editor.exe','chrome.exe','preview.exe','render.exe','msedge.exe','cargo.exe','runner.exe','rustc.exe','code.exe']
  const count=166, peak=90
  const panes=Array.from({length:count},(_,i)=>({
    name:i===peak?'worker.exe':names[Math.floor(Math.random()*names.length)],
    load:i===peak?81:Math.round(2+Math.random()*9+54*Math.exp(-Math.abs(i-peak)/7)),
    lift:0,velocity:0,a:[0,0],b:[0,0],top:[0,0]
  }))
  const crest=[1,.85,.77,.71,.64,.59,.53,.45,.4,.34,.29,.26,.23,.17,.15,.13,.1,.08,.07,.05,.04,.03,.02,.01]
  let first=0, last=count-1, selected=peak, scene, shadow, tracks=[], previous=0, frame=0, settle=true
  let scroll=0, active=false, entry=performance.now()
  const motion=$('.motion')
  let paused=false, rotation=0, lastTick=0, holdTimer
  const wrap=i=>(i+count)%count
  const sourceAt=i=>wrap(i-Math.floor(rotation))
  const peakSlot=()=>wrap(peak+Math.floor(rotation))
  function release(){
    clearTimeout(holdTimer)
    active=false
    select(peakSlot())
  }
  motion.onclick=()=>{
    paused=!paused
    motion.classList.toggle('paused',paused)
    motion.title=paused?'Resume ring':'Pause ring'
    motion.setAttribute('aria-label',motion.title)
    requestDraw()
  }
  function select(index) {
    selected=clamp(index,first,last)
    const source=active?sourceAt(selected):peak
    const pane=panes[source]
    const second=source-64
    const time=(second<0?'−':'')+String(Math.floor(Math.abs(second)/60)).padStart(2,'0')+':'+String(Math.abs(second)%60).padStart(2,'0')
    if(heroTime.textContent!==time || heroRunning.textContent!==pane.name || heroLoad.textContent!==pane.load+'%'){
      heroTime.textContent=time
      heroRunning.textContent=pane.name
      heroLoad.textContent=pane.load+'%'
      markerWidth=marker.offsetWidth
    }
    plot.setAttribute('aria-valuenow',selected)
    plot.setAttribute('aria-valuetext',time+' '+pane.name+' '+pane.load+'%')
    requestDraw()
  }
  function cubic(p,t) {
    const s=1-t
    return p[0]*s*s*s+3*p[1]*t*s*s+3*p[2]*t*t*s+p[3]*t*t*t
  }
  function point(i,inner,out) {
    const {w,h}=scene
    const m=mobile.matches
    const a=inner?1:0
    const t=i<60?i/60:i<121?(i-60)/61:(i-121)/44
    let x,y
    if(i<60){
      x=cubic([885+310*a,610+264*a,125+178*a,125+178*a],t)
      y=cubic([-76,60,258+50*a,514+15*a],t)
    }else if(i<121){
      x=cubic([125+178*a,125+178*a,565-15*a,1020-62*a],t)
      y=cubic([514+15*a,875-108*a,1000-72*a,1000-72*a],t)
    }else{
      x=cubic([1020-62*a,1320-75*a,1640-98*a,1860-120*a],t)
      y=cubic([1000-72*a,1000-72*a,944-69*a,744-66*a],t)
    }
    const narrow=w/h<1
    if (narrow) {
      x=x*(m?1.18:1.04)-(m?185:95)
      y=y*.87+90
    }
    const px=x*w/1536, py=y*h/1024
    if(out){out[0]=px;out[1]=py;return out}
    return [px,py]
  }
  function shadows() {
    if(!shadow){
      shadow=document.createElement('canvas')
      shadow.className='ring-shadow'
      shadow.setAttribute('aria-hidden','true')
      plot.before(shadow)
    }
    const {w,h,d}=scene
    shadow.width=plot.width
    shadow.height=plot.height
    const mask=document.createElement('canvas')
    mask.width=Math.ceil(w*.65)
    mask.height=Math.ceil(h*.65)
    const ctx=mask.getContext('2d')
    ctx.scale(.65,.65)
    for (const pane of panes) {
      const {a,b}=pane
      const base=h*.078
      const cast = p => [p[0]-Math.min(base*.87,w*.084),p[1]+base*.22]
      ctx.fillStyle=gradient(ctx,a,cast(a),[[0,'#3a197625'],[1,'#53268800']])
      ctx.fill(polygon([a,b,cast(b),cast(a)]))
      ctx.strokeStyle='#4513992a'
      ctx.lineWidth=Math.max(2,w/190)
      ctx.beginPath()
      ctx.moveTo(...a);ctx.lineTo(...b);ctx.stroke()
    }
    const output=shadow.getContext('2d')
    output.filter='blur('+Math.max(2,4*w*d/1536)+'px)'
    output.globalAlpha=.62
    output.drawImage(mask,0,0,shadow.width,shadow.height)
  }
  function placeMarker(x,y) {
    const {w,h,bar,titleEnd,edge,introY,floor}=scene
    const crowd=active || y>h*.6 || y<h*.4
    if(crowd!==markerSolid){markerSolid=crowd;marker.classList.toggle('solid',crowd)}
    const width=markerWidth||marker.offsetWidth
    const arm=Math.min(w*.05,80)
    const flip=x+arm+width+22>w && x>width+22
    const left=clamp(x+(flip?-width-arm-10:arm+10),8,w-width-8)
    let top=clamp(y,Math.max(bar,titleEnd)+18,h-24)
    const blocked=left+width>edge-8 && top>introY-20 && top<floor+20
    if(blocked)top=top<lerp(introY,floor,.45)?introY-22:Math.min(floor+22,h-20)
    marker.style.transform='translate3d('+left+'px,calc('+top+'px - 50%),0)'
    const ctx=scene.ctx
    ctx.strokeStyle=dark()?'#c3b4ff':'#5731fb'
    ctx.lineWidth=1.5
    ctx.beginPath();ctx.moveTo(x,y);if(blocked)ctx.lineTo(x,top);ctx.lineTo(flip?left+width+5:left-5,top);ctx.stroke()
    ctx.fillStyle='#fff'
    ctx.beginPath();ctx.arc(x,y,Math.max(3,w/300),0,Math.PI*2);ctx.fill();ctx.stroke()
  }
  function drawHero(time,dt) {
    if(!scene || scroll>=1 || document.hidden) return
    const {ctx,w,h}=scene
    const night=dark()
    const still=reduced.matches
    const elapsed=lastTick?Math.min(time-lastTick,75):0
    lastTick=time
    if(!still && !paused && !active){
      const slot=peakSlot()
      const speed=6+6*clamp(Math.max(38-slot,slot-143)/18,0,1)
      rotation=wrap(rotation+elapsed*speed/1000)
      settle=false
    }
    const offset=rotation%1
    const focus=active?selected:peakSlot()
    if(!active && selected!==clamp(focus,first,last)){
      selected=clamp(focus,first,last)
      plot.setAttribute("aria-valuenow",selected)
    }
    const {edge,floor,bar}=scene
    ctx.clearRect(0,0,w,h)
    const thickness=Math.max(1.35,w/385)
    for (let i=0;i<count;i++) {
      const p=panes[i]
      const position=i+offset
      point(position,false,p.a)
      point(position,true,p.b)
      const sample=panes[sourceAt(i)]
      const distance=Math.abs(i-focus)
      const target=active?Math.exp(-distance*.29):0
      const speed=24-Math.min(distance,12)
      if(still){p.lift=0;p.velocity=0}
      else {
        const accel=(target-p.lift)*speed*speed-1.6*speed*p.velocity
        p.velocity+=dt*accel
        p.lift+=dt*p.velocity
        if(Math.abs(p.velocity)+Math.abs(target-p.lift)>.002)settle=false
      }
      const phase=still?1:clamp((time-entry-1.6*i)/590,0,1)
      if(phase<1)settle=false
      const growth=1-(1-phase)**3
      const rise=mobile.matches?.06:.084
      const clearance=clamp((edge-Math.max(p.a[0],p.b[0]))/(w*.12),0,1)
      const limit=Math.max(h*.064,Math.min(p.a[1],p.b[1])-floor-h*.045)
      const baseline=h*.064
      const available=clamp((limit-baseline)/(h*.28),0,1)
      const scale=position<64?1:lerp(available,1,clearance)
      const height=(baseline+(sample.base-baseline)*scale)*growth*(still?1:1-.52*scroll)+p.lift*rise*h*scale
      const tilt=(Math.sin((position-60)*.036)*.006+p.lift*clamp(i-focus,-5,5)*.004+(still?0:scroll*.045))*w
      p.top[0]=p.b[0]+tilt
      p.top[1]=p.b[1]-height
      if(Math.min(p.a[0],p.b[0])+Math.min(0,tilt)>w || Math.max(p.a[1],p.b[1])<0 || Math.min(p.a[1],p.b[1])-height>h){
        p.face=false
        continue
      }
      plate(ctx,scene.grads,p.a,p.b,height,thickness,i===focus,night,tilt,scene.d)
      p.face=true
    }
    const p=panes[focus]
    const fade=active?1:clamp(Math.min((w-p.b[0])/(w*.07),(p.b[1]-bar)/(h*.09)),0,1)
    marker.style.opacity=fade
    if(!fade)return
    const fraction=clamp(Math.min((p.b[1]-bar-9)/Math.max(1,p.b[1]-p.top[1]),(w-p.b[0]-8)/Math.max(1,p.top[0]-p.b[0])),0,1)
    placeMarker(lerp(p.b[0],p.top[0],fraction),lerp(p.b[1],p.top[1],fraction)+5)
  }
  function drawTrack(track,dt,time) {
    const {canvas,ctx,w,h,values}=track
    const box=canvas.getBoundingClientRect()
    if(box.top>=innerHeight || box.bottom<=0) return
    const night=dark()
    const f=reduced.matches?1:clamp((innerHeight-box.top)/(h*.96),0,1)
    const goal=track.target
    const delta=goal-track.position
    track.position+=delta*(reduced.matches?1:Math.min(1,dt*14))
    if(Math.abs(delta)>.0005)settle=false
    const chosen=track.hover?Math.round(track.position*(values.length-1)):track.feature
    if(track.last===chosen && track.progress===f && track.night===night && track.hovered===track.hover && !track.hover)return
    Object.assign(track,{last:chosen,progress:f,night,hovered:track.hover})
    const n=values.length
    ctx.clearRect(0,0,w,h)
    const step=w/(n+3)
    for(let i=0;i<n;i++){
      if(values[i]===null)continue
      const u=i/(n-1)
      const x=step*(i+1.5)
      const y=h*(track.arc?.89-.4*(2*u-1)**2:.83)
      const lean=(.68-u)*step*2.7
      const a=[x,y], b=[x+lean,y-h*.09]
      const pulse=track.hover?Math.exp(-Math.abs(u-track.position)*18):0
      const height=h*(.12+values[i]*.48+pulse*.14)*(.2+.8*clamp(f*1.35-.35*u,0,1))
      ctx.fillStyle=gradient(ctx,a,[x-step,y+h*.14],[[0,'#45109c66'],[1,'#45109c00']])
      ctx.fill(polygon([a,b,[b[0]-step*1.4,b[1]+h*.15],[x-step*1.4,y+h*.15]]))
      plate(ctx,track.grads,a,b,height,Math.max(1,step*.17),(track.hover?Math.round(track.position*(n-1)):track.feature)===i,night,0,track.d)
    }
  }
  function adjustQuality(time){
    if(!scene || scroll>=.05 || document.hidden || reduced.matches || paused){
      lastFrameStamp=0
      gapSum=0
      gapCount=0
      return
    }
    if(lastFrameStamp){
      const gap=time-lastFrameStamp
      if(gap>0 && gap<50){
        if(qualityCooldown>0){qualityCooldown--;gapSum=0;gapCount=0}
        else {
          gapSum+=gap
          gapCount++
          if(gapCount>=40){
            const average=gapSum/gapCount
            gapSum=0
            gapCount=0
            if(average>18.2 && quality>MIN_QUALITY+.01){
              quality=Math.max(MIN_QUALITY,quality*.72)
              qualityCooldown=25
              resize()
            }
          }
        }
      }
    }
    lastFrameStamp=time
  }
  function draw(time){
    frame=0
    const dt=clamp((time-previous)/1000,.002,.03)
    previous=time
    adjustQuality(time)
    settle=true
    if(scroll>0)updateLaptop()
    drawHero(time,dt)
    if(scroll>0)tracks.forEach(t=>drawTrack(t,dt,time))
    if(!settle)requestDraw()
  }
  function requestDraw(){if(!frame)frame=requestAnimationFrame(draw)}
  function updateScroll(){
    if(!scene)return
    scroll=clamp(scrollY/scene.h,0,1)
    header.classList.toggle('scrolled',scrollY>12)
    requestDraw()
  }
  function resize(){
    if(!plot.clientWidth || !plot.clientHeight)return
    scene=fit(plot,quality)
    scene.grads=makeHeroGradients(scene.ctx)
    measureHero()
    markerWidth=marker.offsetWidth
    panes.forEach((p,i)=>{
      p.a=point(i+rotation%1,false)
      p.b=point(i+rotation%1,true)
      const distance=Math.abs(i-peak)
      const amount=(crest[distance]||0)*(i<peak?Math.max(0,1-distance*.058):1)
      p.base=scene.h*(.064+amount*(mobile.matches?.265:.25)+.009*Math.sin(i*.65)**2)
    })
    const visible=p=>p.b[1]>header.offsetHeight+12 && p.b[0]<scene.w-10
    first=Math.max(0,panes.findIndex(visible))
    last=Math.max(peak,panes.findLastIndex(visible))
    plot.setAttribute('aria-valuemin',first)
    plot.setAttribute('aria-valuemax',last)
    select(selected)
    shadows()
    tracks=all('[data-series],.ribs').map(canvas=>{
      const arc=canvas.classList.contains('ribs')
      const data=arc?Array.from({length:76},(_,i)=>.24+.16*Math.cos(i*.22)):JSON.parse(canvas.dataset.series)
      const min=Math.min(...data.filter(v=>v!==null))
      const range=Math.max(1,Math.max(...data)-min)
      const values=[]
      const stride=arc?1:Math.ceil(data.length/45)
      for(let i=0;i<data.length;i+=stride){
        const group=data.slice(i,i+stride)
        values.push(group.includes(null)?null:(Math.max(...group)-min)/range)
      }
      const fitted=fit(canvas)
      const track={...fitted,grads:makeHeroGradients(fitted.ctx),values,arc,feature:!arc&&canvas===all("[data-series]")[0]?values.indexOf(1):-1,position:.5,target:.5,hover:false}
      const parent=arc?canvas:canvas.parentNode
      parent.onpointermove=e=>{
        const rect=canvas.getBoundingClientRect()
        track.target=clamp((e.clientX-rect.left)/rect.width,0,1)
        track.hover=true
        requestDraw()
      }
      parent.onfocus=()=>{track.hover=true;requestDraw()}
      parent.onblur=parent.onpointerleave=()=>{track.hover=false;requestDraw()}
      return track
    })
    updateScroll()
  }
  function pick(e) {
    const box=plot.getBoundingClientRect()
    const x=e.clientX-box.left,y=e.clientY-box.top
    let next=-1
    for(let i=last;i>=first;i--){
      const p=panes[i]
      if(!p.face)continue
      const ax=p.a[0], ay=p.a[1]
      const ux=p.b[0]-ax, uy=p.b[1]-ay
      const vx=p.top[0]-p.b[0], vy=p.top[1]-p.b[1]
      const det=ux*vy-uy*vx
      if(!det)continue
      const px=x-ax, py=y-ay
      const s=(px*vy-vx*py)/det
      const t=(ux*py-px*uy)/det
      if(s>=0&&s<=1&&t>=0&&t<=1){next=i;break}
    }
    if(next<0){
      let best=mobile.matches?42:25
      panes.forEach((p,i)=>{
        const dist=Math.hypot((p.a[0]+p.b[0])/2-x,(p.a[1]+p.b[1]-panes[sourceAt(i)].base)/2-y)
        if(dist<best){best=dist;next=i}
      })
    }
    if(next<0){if(active)release();return}
    clearTimeout(holdTimer)
    if(e.pointerType==='touch')holdTimer=setTimeout(release,2400)
    active=true
    select(next)
  }
  plot.onpointermove=pick
  plot.onpointerdown=e=>{plot.setPointerCapture(e.pointerId);pick(e)}
  plot.onpointerleave=e=>{if(e.pointerType!=='touch')release()}
  plot.onpointercancel=release
  plot.onkeydown=e=>{
    const current=active?selected:clamp(peakSlot(),first,last)
    const commands={ArrowRight:current+1,ArrowUp:current+1,ArrowLeft:current-1,ArrowDown:current-1,Home:first,End:last,Escape:peakSlot()}
    if(Object.hasOwn(commands,e.key)){
      e.preventDefault()
      clearTimeout(holdTimer)
      active=e.key!=='Escape'
      select(commands[e.key])
    }
  }
  plot.onblur=release
  addEventListener('resize',resize)
  addEventListener('scroll',updateScroll,{passive:true})
  document.addEventListener('visibilitychange',()=>{lastTick=0;lastFrameStamp=0;gapSum=0;gapCount=0;requestDraw()})
  reduced.addEventListener('change',()=>{rotation=0;release();updateLaptop()})
  mobile.addEventListener('change',()=>openMenu(false))
  new MutationObserver(requestDraw).observe(document.documentElement,{attributes:true,attributeFilter:['data-theme']})
  function measureHero(){
    if(!scene)return
    const intro=$('.intro'),title=$('h1')
    scene.bar=header.offsetHeight
    scene.titleEnd=title.offsetTop+title.offsetHeight
    scene.edge=intro.offsetLeft
    scene.introY=intro.offsetTop
    scene.floor=scene.introY+intro.offsetHeight
  }
  document.fonts.ready.then(()=>{measureHero();requestDraw()})
  resize()
  select(peak)
})()

import React, { useEffect, useMemo, useRef, useState } from 'react'
import { createRoot } from 'react-dom/client'
import './style.css'
import QRCode from 'qrcode'

const api = async (path: string, opts?: RequestInit) => {
  const r = await fetch(path, { headers: { 'Content-Type': 'application/json' }, ...opts })
  const data = await r.json().catch(() => ({}))
  if (!r.ok) throw new Error(data.error || 'Error')
  return data
}
const gb = (n: number) => (n / 1e9).toFixed(1) + ' GB'
const uptime = (s: number) => `${Math.floor(s / 86400)}d ${Math.floor(s % 86400 / 3600)}h ${Math.floor(s % 3600 / 60)}m`
const clock = (s: number) => [s / 3600, s % 3600 / 60, s % 60].map(v => String(Math.floor(v)).padStart(2, '0')).join(':')
type View = 'panel' | 'energia' | 'archivos' | 'programas' | 'actividad' | 'mas'
const NAV: [View, string, string][] = [
  ['panel', 'Panel', '◉'], ['energia', 'Energía', '⏻'], ['archivos', 'Archivos', '▦'],
  ['programas', 'Programas', '▤'], ['mas', 'Más', '✦'], ['actividad', 'Actividad', '≣'],
]


const APP_ICONS: [RegExp,string][] = [[/chrome/i,'chrome'],[/spotify/i,'spotify'],[/explorador|explorer|archivos/i,'explorer'],[/opencode|terminal|consola/i,'opencode'],[/visual|vs ?code/i,'vscode'],[/discord/i,'discord'],[/steam/i,'steam'],[/obs/i,'obs'],[/telegram/i,'telegram'],[/whatsapp/i,'whatsapp'],[/firefox/i,'firefox'],[/edge/i,'edge'],[/notion/i,'notion'],[/vlc/i,'vlc']]
const iconFor = (name:string) => '/icons/' + (APP_ICONS.find(([r])=>r.test(name))?.[1] || 'generic') + '.svg'
function ProgIcon({name}:{name:string}){return <img className="prog-img" src={iconFor(name)} alt="" aria-hidden="true" loading="lazy" onError={e=>{(e.target as HTMLImageElement).src='/icons/generic.svg'}}/>}
function HoldButton({label,onDone}:{label:string;onDone:()=>void}){
  const [p,setP]=useState(0); const t=useRef<any>(null)
  const start=()=>{const t0=Date.now(); t.current=setInterval(()=>{const v=Math.min(100,(Date.now()-t0)/12); setP(v); if(v>=100){clearInterval(t.current); setP(0); onDone()}},16)}
  const stop=()=>{clearInterval(t.current); setP(0)}
  return <button className="danger hold" onPointerDown={start} onPointerUp={stop} onPointerLeave={stop}
    aria-label={label+' (mantén pulsado)'}><i style={{width:p+'%'}}/>{p>0?'Mantén… '+Math.round(p)+'%':label+' · mantén'}</button>
}

function Gauge({ value, label, sub, hue }: { value: number; label: string; sub: string; hue: string }) {
  const v = Math.min(100, Math.max(0, value)), c = 2 * Math.PI * 52
  return <div className="card gauge" role="img" aria-label={`${label}: ${v.toFixed(0)} por ciento`}>
    <svg viewBox="0 0 120 120" aria-hidden="true">
      <circle cx="60" cy="60" r="52" className="track" />
      <circle cx="60" cy="60" r="52" className="arc" stroke={hue}
        strokeDasharray={c} strokeDashoffset={c * (1 - v / 100)} />
    </svg>
    <div className="gauge-num">{v.toFixed(0)}<small>%</small></div>
    <h2>{label}</h2><small>{sub}</small>
  </div>
}

function Spark({ data, hue, label }: { data: number[]; hue: string; label: string }) {
  const pts = data.length > 1 ? data : [0, ...data]
  const max = Math.max(100, ...pts)
  const line = pts.map((v, i) => `${i / (pts.length - 1) * 300},${76 - v / max * 68}`).join(' ')
  return <div className="card spark">
    <div className="card-head"><h2>{label}</h2><span className="live"><i />en directo</span></div>
    <svg viewBox="0 0 300 80" preserveAspectRatio="none" role="img" aria-label={`Gráfica de ${label}, último valor ${pts[pts.length - 1].toFixed(0)} por ciento`}>
      <polygon points={`0,80 ${line} 300,80`} fill={hue} opacity="0.14" />
      <polyline points={line} fill="none" stroke={hue} strokeWidth="2.5" strokeLinejoin="round" />
    </svg>
    <small>Últimos {pts.length * 2} segundos · ahora {pts[pts.length - 1].toFixed(0)}%</small>
  </div>
}


function Onboarding({data,onClose,toast,refresh}:{data:any;onClose:()=>void;toast:(m:string)=>void;refresh:()=>void}){
  const d=data.detected, saved=data.saved
  const [name,setName]=useState(saved.pc_name||d.hostname||'Mi PC')
  const [mac,setMac]=useState(saved.mac||d.networks?.[0]?.mac||'')
  const [roots,setRoots]=useState<string[]>(saved.roots?.length?saved.roots:[d.home,...(d.folders||[])].filter(Boolean))
  const [progs,setProgs]=useState<any[]>(d.programs||[])
  const save=async()=>{try{await api('/api/onboard',{method:'POST',body:JSON.stringify({pc_name:name,mac,roots,programs:progs})});
    localStorage.setItem('mipc-mac',mac); toast('✅ Tu PC está configurado'); onClose(); refresh()}catch(e:any){toast(e.message)}}
  return <div className="modal-back"><section className="card modal" role="dialog" aria-label="Configura tu PC">
    <h2>🖥️ Configura tu PC</h2>
    <p className="empty">MiPC ha detectado esto en <strong>tu</strong> equipo. Edita lo que quieras: es tu información, nadie más la ve.</p>
    <label>Nombre de tu PC<input value={name} onChange={e=>setName(e.target.value)}/></label>
    <label>MAC para encenderlo (Wake on LAN)<input value={mac} onChange={e=>setMac(e.target.value)} placeholder="AA:BB:CC:DD:EE:FF"/></label>
    {d.networks?.map((n:any)=><button key={n.mac} className="chip" onClick={()=>setMac(n.mac)}>{n.name} · {n.mac} · {n.ips?.[0]||''}</button>)}
    <h3>Carpetas</h3>
    {roots.map((r,i)=><div className="row" key={i}><input value={r} aria-label="Carpeta" onChange={e=>setRoots(roots.map((x,j)=>j===i?e.target.value:x))}/>
      <button className="ghost" onClick={()=>setRoots(roots.filter((_,j)=>j!==i))}>Quitar</button></div>)}
    <button className="ghost" onClick={()=>setRoots([...roots,''])}>+ Añadir carpeta</button>
    <h3>Programas detectados</h3>
    <div className="chips">{progs.map((pr:any)=><span className="chip" key={pr.name}><ProgIcon name={pr.name}/>{pr.name}</span>)}
    {progs.length===0&&<small>No se detectaron programas conocidos; añádelos luego en Programas.</small>}</div>
    <div className="row"><button className="primary big-btn" onClick={save}>Guardar y empezar</button>
    <button className="ghost" onClick={onClose}>Ahora no</button></div>
  </section></div>
}


function VoiceControl({programs,toast,setView,media,powerReq}:{programs:any[];toast:(m:string)=>void;setView:(v:View)=>void;media:(a:string,v?:number)=>void;powerReq:(a:string,min:number)=>void}){
  const [listening,setListening]=useState(false); const [heard,setHeard]=useState('')
  const speak=(t:string)=>{try{const u=new SpeechSynthesisUtterance(t);u.lang='es-ES';speechSynthesis.speak(u)}catch{}}
  const run=async(raw:string)=>{
    const t=raw.toLowerCase(); setHeard(raw)
    const confirmDanger=(label:string,fn:()=>void)=>{ if(confirm(`🎙️ Has dicho «${raw}». ¿Seguro que quieres ${label}?`)){fn();speak('Hecho')} else speak('Cancelado') }
    if(t.includes('apaga')||t.includes('apagar')){const m=t.match(/(\d+)\s*min/);const min=m?Number(m[1]):0;
      confirmDanger(`apagar el PC ${min?`en ${min} minutos`:'ahora'}`,()=>powerReq('shutdown',min))}
    else if(t.includes('enciende')||t.includes('encender')||t.includes('despierta')){setView('energia');speak('Pulsa Encender ahora para despertar tu PC');toast('⚡ Pulsa «Encender ahora»')}
    else if(t.includes('libera')||t.includes('memoria')||t.includes('ram')){
      const r=await api('/api/memory/reduct',{method:'POST'}); speak(`Memoria liberada. De ${r.before_mb} a ${r.after_mb} megas`); toast(`🧹 RAM ${r.before_mb} → ${r.after_mb} MB`)}
    else if(t.includes('cine')){await media('play_pause');await media('brightness',25);speak('Modo cine activado')}
    else if(t.includes('dormir')||t.includes('a dormir')){confirmDanger('rutina a dormir: apagar en 30 minutos',()=>powerReq('shutdown',30))}
    else if(t.includes('juego')||t.includes('jugar')){const r=await api('/api/memory/reduct',{method:'POST'});speak(`Modo juego: memoria liberada, ${r.after_mb} megas en uso`);toast('🎮 Modo juego listo')}
    else if(t.includes('fuera')){await api('/api/away',{method:'POST'});setView('energia');speak('Modo estoy fuera. Bloquea o apaga con temporizador')}
    else if(t.includes('discord')){try{await api('/api/discord/share',{method:'POST',body:JSON.stringify({kind:'status'})});speak('Estado enviado a Discord')}catch(e:any){toast(e.message)}}
    else if(t.includes('abre')||t.includes('abrir')){
      const pr=programs.find((p:any)=>t.includes(p.name.toLowerCase()))
      if(pr){await api(`/api/programs/${pr.id}/launch`,{method:'POST'});speak(`Abriendo ${pr.name}`)}else speak('No encuentro ese programa en MiPC')}
    else speak('No te he entendido. Prueba: apaga en 30 minutos, libera RAM o modo cine')
  }
  const start=()=>{
    const SR=(window as any).SpeechRecognition||(window as any).webkitSpeechRecognition
    if(!SR){toast('Tu navegador no soporta voz. Prueba Chrome en Android.');return}
    const rec=new SR(); rec.lang='es-ES'; rec.interimResults=false
    rec.onresult=(e:any)=>run(e.results[0][0].transcript)
    rec.onend=()=>setListening(false); rec.onerror=()=>{setListening(false);toast('No se pudo escuchar')}
    setListening(true); rec.start()
  }
  return <section className="card"><h2>🎙️ Control por voz (gratis)</h2>
    <p className="empty">Di: «apaga en 30 minutos», «enciende mi PC», «libera RAM», «modo cine», «modo juego», «a dormir», «estoy fuera», «abre Spotify».</p>
    <button className={listening?'danger big-btn':'primary big-btn'} onClick={start}>{listening?'🔴 Escuchando…':'🎙️ Hablar'}</button>
    {heard&&<p className="empty">Has dicho: «{heard}»</p>}
    <div className="chips">
      <button className="chip" onClick={()=>run('a dormir')}>🌙 Rutina a dormir</button>
      <button className="chip" onClick={()=>run('modo juego')}>🎮 Rutina juego</button>
      <button className="chip" onClick={()=>run('modo cine')}>🎬 Rutina cine</button>
    </div>
    <small className="fine">Las acciones peligrosas piden confirmación. La voz usa la Web Speech API de tu navegador, sin coste.</small>
  </section>
}

function App() {
  const [state, setState] = useState<any>(null)
  const [status, setStatus] = useState<any>(null)
  const [programs, setPrograms] = useState<any[]>([])
  const [files, setFiles] = useState<any>(null)
  const [path, setPath] = useState('')
  const [log, setLog] = useState<any[]>([])
  const [pending, setPending] = useState<any>(null)
  const [shot, setShot] = useState<string | null>(null)
  const [msg, setMsg] = useState('')
  const [view, setView] = useState<View>('panel')
  const [hist, setHist] = useState<{ cpu: number[]; ram: number[] }>({ cpu: [], ram: [] })
  const [nowS, setNowS] = useState(Date.now() / 1000)
  const [confirming, setConfirming] = useState<string | null>(null)
  const [form, setForm] = useState({ password: '', code: '', setupCode: '', password2: '', delayMin: 0, mac: localStorage.getItem('mipc-mac') || '', progName: '', progCmd: '', clip: '', link: '', noteTitle: '', noteBody: '', webhook: '', search: '', bright: 70 })
  const [searchRes, setSearchRes] = useState<any[]>([])
  const [notes, setNotes] = useState<any[]>([])
  const [onb, setOnb] = useState<any>(null)
  const [showOnb, setShowOnb] = useState(false)
  const [accent,setAccent]=useState(localStorage.getItem('mipc-accent')||'#22d3ee')
  useEffect(()=>{document.documentElement.style.setProperty('--cyan',accent);localStorage.setItem('mipc-accent',accent)},[accent])
  const [mem,setMem]=useState<any>(null)
  const [qr,setQr]=useState('')
  const [faSecret,setFaSecret]=useState<any>(null)
  const [faQr,setFaQr]=useState('')
  const [faCode,setFaCode]=useState('')
  const [faPass,setFaPass]=useState('')
  const [alerts,setAlerts]=useState<any[]>([])
  const [widget,setWidget]=useState<any>(null)
  const [favs, setFavs] = useState<string[]>(() => JSON.parse(localStorage.getItem('mipc-favs') || '[]'))
  const toggleFav = (id: string) => { const f = favs.includes(id) ? favs.filter(x => x !== id) : [...favs, id]; setFavs(f); localStorage.setItem('mipc-favs', JSON.stringify(f)) }
  const media = async (action: string, value?: number) => { try { const r = await api('/api/media', { method: 'POST', body: JSON.stringify({ action, value }) }); toast(r.ok ? 'Hecho en tu PC' : 'Tu PC no aceptó la acción') } catch (e: any) { toast(e.message) } }
  const toast = (m: string) => { setMsg(m); setTimeout(() => setMsg(''), 4500) }

  const refresh = async () => {
    const s = await api('/api/state'); setState(s)
    if (s.authenticated) {
      setStatus(await api('/api/status'))
      setPrograms((await api('/api/programs')).programs)
      setFiles(await api(`/api/files?path=${encodeURIComponent(path)}`))
      setLog((await api('/api/activity')).entries)
      setPending((await api('/api/power/pending')).pending)
      if (!s.onboarded) { setOnb(await api('/api/onboard')); setShowOnb(true) }
    }
  }
  useEffect(() => { refresh().catch(e => toast(e.message)) }, [path])
  useEffect(() => {
    if (!state?.authenticated) return
    const poll = () => {
      api('/api/status').then((st: any) => {
        setStatus(st)
        setHist(h => ({
          cpu: [...h.cpu, st.cpu_percent].slice(-45),
          ram: [...h.ram, st.ram_total ? st.ram_used / st.ram_total * 100 : 0].slice(-45),
        }))
      }).catch(() => {})
      api('/api/power/pending').then((r: any) => setPending(r.pending)).catch(() => {})
      api('/api/alerts').then((r:any)=>{setAlerts(r.alerts||[]); const hot=(r.alerts||[]).find((a:any)=>a.kind==='calor'); if(hot&&'Notification' in window&&Notification.permission==='granted') new Notification('MiPC: aviso de calor',{body:hot.message})}).catch(()=>{})
      api('/api/widget').then(setWidget).catch(()=>{})
    }
    poll()
    const t = setInterval(poll, 2000)
    const c = setInterval(() => setNowS(Date.now() / 1000), 500)
    return () => { clearInterval(t); clearInterval(c) }
  }, [state?.authenticated])

  const remaining = pending ? Math.max(0, pending.execute_at - nowS) : 0
  const ringPct = pending?.delay_secs ? remaining / pending.delay_secs : 0
  const crumbs = useMemo(() => path ? path.split('/') : [], [path])

  if (!state) return <main className="auth"><div className="auth-card"><div className="logo">⏻</div><h1>MiPC</h1><p>{msg || 'Conectando…'}</p></div></main>

  if (!state.configured || !state.authenticated) {
    const setup = !state.configured
    const submit = async () => {
      try {
        if (setup) { if(form.password!==form.password2) throw new Error('Las contraseñas no coinciden.')
          await api('/api/setup', { method: 'POST', body: JSON.stringify({ password: form.password, setup_code: form.setupCode }) })
          toast('Cuenta creada ✓ Entra con tu contraseña. El 2FA es opcional en Ajustes.')
        } else await api('/api/login', { method: 'POST', body: JSON.stringify(form) })
        refresh()
      } catch (e: any) { toast(e.message) }
    }
    return <main className="auth">
      <div className="aurora" aria-hidden="true" />
      <form className="auth-card" onSubmit={e => { e.preventDefault(); submit() }}>
        <div className="logo" aria-hidden="true">⏻</div>
        <h1>MiPC</h1>
        <p>{setup ? 'Bienvenido. 1) Escribe el código que muestra MiPC en tu PC. 2) Crea tu contraseña.' : `Tu PC, en tu bolsillo · ${state.hostname}`}</p>
        <label>Contraseña
          <input type="password" autoComplete={setup ? 'new-password' : 'current-password'} value={form.password}
            onChange={e => setForm({ ...form, password: e.target.value })} required />
        </label>
        {setup && <><label>Código de instalación (en la ventana de MiPC)
          <input autoComplete="one-time-code" placeholder="8 caracteres" value={form.setupCode} onChange={e=>setForm({...form,setupCode:e.target.value.toUpperCase()})} required /></label>
        <label>Repite la contraseña<input type="password" autoComplete="new-password" value={form.password2} onChange={e=>setForm({...form,password2:e.target.value})} required /></label></>}
        {!setup && state.two_factor_required && <label>Código 2FA
          <input inputMode="numeric" autoComplete="one-time-code" placeholder="6 dígitos" value={form.code}
            onChange={e => setForm({ ...form, code: e.target.value })} required />
        </label>}
        <button className="primary big-btn" type="submit">{setup ? 'Crear cuenta' : 'Entrar'}</button>
        {msg && <p className="msg" role="status">{msg}</p>}
        <small className="fine">Privado con Tailscale · contraseña (2FA opcional) · sin exposición a internet</small>
      </form>
    </main>
  }

  const power = async (action: string) => {
    try {
      const r = await api('/api/power', {
        method: 'POST',
        body: JSON.stringify({ action, delay_secs: Math.round(form.delayMin * 60), confirm: true }),
      })
      setConfirming(null); toast('Programado: ' + r.scheduled); refresh()
    } catch (e: any) { toast(e.message) }
  }
  const powerReq=async(action:string,min:number)=>{try{const r=await api('/api/power',{method:'POST',body:JSON.stringify({action,delay_secs:min*60,confirm:true})});toast('Programado: '+r.scheduled);refresh()}catch(e:any){toast(e.message)}}
  const ACTIONS: [string, string, string][] = [
    ['shutdown', 'Apagar', '⏻'], ['restart', 'Reiniciar', '↻'], ['suspend', 'Suspender', '☾'], ['lock', 'Bloquear', '🔒'],
  ]

  return <div className="shell">
    <div className="aurora" aria-hidden="true" />
    <aside className="sidebar">
      <div className="brand"><span className="logo sm" aria-hidden="true">⏻</span>
        <div><strong>MiPC</strong><small>{state.hostname}</small></div></div>
      <nav aria-label="Secciones">
        {NAV.map(([v, label, icon]) =>
          <button key={v} className={view === v ? 'active' : ''} aria-current={view === v ? 'page' : undefined}
            onClick={() => setView(v)}><span aria-hidden="true">{icon}</span>{label}</button>)}
      </nav>
      <div className="side-status">
        <span className="live"><i />conectado</span>
        <small>Encendido {status && uptime(status.uptime_secs)}</small>
        <button className="ghost" onClick={async () => { await api('/api/logout', { method: 'POST' }); refresh() }}>Salir</button>
      </div>
    </aside>

    <main className="content">
      <header className="topbar">
        <div><h1>{NAV.find(n => n[0] === view)?.[1]}</h1><small>{state.hostname} · {status && `encendido ${uptime(status.uptime_secs)}`}</small></div>
        <span className="live pill"><i />en directo</span>
      </header>
      {msg && <p className="msg toast" role="status">{msg}</p>}
      {showOnb && onb && <Onboarding data={onb} onClose={()=>setShowOnb(false)} toast={toast} refresh={refresh}/>}

      {pending && <section className="card countdown" aria-live="polite">
        <svg viewBox="0 0 120 120" aria-hidden="true">
          <circle cx="60" cy="60" r="52" className="track" />
          <circle cx="60" cy="60" r="52" className="arc warn-arc"
            strokeDasharray={2 * Math.PI * 52} strokeDashoffset={2 * Math.PI * 52 * (1 - ringPct)} />
        </svg>
        <div>
          <h2>{{ shutdown: 'Apagar', restart: 'Reiniciar', suspend: 'Suspender', lock: 'Bloquear' }[pending.action as string] || pending.label} programado</h2>
          <p className="count-num">{clock(remaining)}</p>
          <small>Se ejecutará a las {new Date(pending.execute_at * 1000).toLocaleTimeString('es-ES')}</small>
        </div>
        <button className="danger" onClick={async () => { await api('/api/power/cancel', { method: 'POST' }); toast('Cancelado'); refresh() }}>
          Cancelar</button>
      </section>}

      <div key={view} className="view">
      {view === 'panel' && <>
        <section className="grid gauges">
          <Gauge value={status?.cpu_percent || 0} label="CPU" hue="#22d3ee"
            sub={`${status?.cpu_cores || '…'} núcleos`} />
          <Gauge value={status ? status.ram_used / status.ram_total * 100 : 0} label="RAM" hue="#a78bfa"
            sub={status ? `${gb(status.ram_used)} de ${gb(status.ram_total)}` : '…'} />
          {status?.disks?.slice(0, 2).map((d: any) =>
            <Gauge key={d.name} value={(1 - d.available / d.total) * 100} label={`Disco ${d.name}`} hue="#34d399"
              sub={`${gb(d.available)} libres de ${gb(d.total)}`} />)}
        </section>
        <section className="grid two">
          <Spark data={hist.cpu} hue="#22d3ee" label="CPU en directo" />
          <Spark data={hist.ram} hue="#a78bfa" label="RAM en directo" />
        </section>
        <section className="card">
          <div className="card-head"><h2>Pantalla del PC</h2>
            <button className="primary" onClick={async () => {
              try {
                const r = await fetch('/api/screenshot'); if (!r.ok) throw new Error((await r.json()).error)
                setShot(URL.createObjectURL(await r.blob()))
              } catch (e: any) { toast(e.message) }
            }}>Capturar ahora</button></div>
          {shot ? <img className="shot" src={shot} alt="Captura de la pantalla del PC" />
            : <p className="empty">Pulsa capturar y verás aquí lo que hay en tu monitor.</p>}
        </section>
        <section className="card"><h2>Procesos con más consumo</h2>
          {status?.processes?.slice(0, 8).map((p: any) =>
            <div className="line" key={p.pid}>
              <span className="proc">{p.name}</span>
              <span className="proc-bar" aria-hidden="true"><i style={{ width: `${Math.min(100, p.cpu)}%` }} /></span>
              <small>{p.cpu.toFixed(0)}% CPU · {gb(p.memory)}</small>
              <button className="ghost danger-ghost" aria-label={`Cerrar ${p.name}`} onClick={async () => {
                if (confirm(`¿Cerrar ${p.name}?`)) {
                  await api('/api/process/kill', { method: 'POST', body: JSON.stringify({ pid: p.pid, confirm: true }) }); refresh()
                }
              }}>Cerrar</button>
            </div>)}
        </section>
      </>}

      {view === 'energia' && <>
        <section className="card wol-hero">
          <div className="wol-icon" aria-hidden="true">⏻</div>
          <h2>Encender mi PC</h2>
          <p className="empty">Wake on LAN: despierta tu PC desde la cama o el sofá, sin levantarte.</p>
          <label>Dirección MAC de tu PC
            <input placeholder="AA:BB:CC:DD:EE:FF" value={form.mac}
              onChange={e => { setForm({ ...form, mac: e.target.value }); localStorage.setItem('mipc-mac', e.target.value) }} /></label>
          <button className="primary big-btn wol-btn" onClick={async () => {
            try { await api('/api/wol', { method: 'POST', body: JSON.stringify({ mac: form.mac || state.mac }) }); toast('⚡ Paquete mágico enviado: tu PC debería encenderse') }
            catch (e: any) { toast(e.message) }
          }}>⚡ Encender ahora</button>
          <details className="wol-guide"><summary>¿No enciende? Guía rápida BIOS + Windows</summary>
            <ol>
              <li><strong>BIOS/UEFI:</strong> al arrancar pulsa Supr o F2 → activa «Wake on LAN» / «Power On by PCI-E» y desactiva «ErP».</li>
              <li><strong>Windows:</strong> Administrador de dispositivos → tu tarjeta de red → Propiedades → Administración de energía → marca «Permitir que este dispositivo reactive el equipo» y «solo un Magic Packet».</li>
              <li><strong>Avanzado:</strong> en la misma tarjeta, «Wake on Magic Packet» = Activado.</li>
              <li><strong>Inicio rápido:</strong> Opciones de energía → desactiva «Inicio rápido» si no despierta apagado del todo.</li>
              <li><strong>Cable:</strong> Wake on LAN funciona por cable Ethernet; por Wi-Fi casi nunca.</li>
              <li><strong>Tu MAC:</strong> en Windows escribe <code>ipconfig /all</code> y copia «Dirección física».</li>
            </ol>
            <small className="fine">Importante: si este PC está apagado, MiPC no puede enviar el paquete. Envíalo desde otro equipo de tu red con <code>mipc wol TU-MAC</code>, o deja MiPC en un mini-PC/Raspberry siempre encendido.</small>
          </details>
        </section>
        <section className="card">
          <h2>Apagar y más · ¿cuándo?</h2>
          <div className="chips" role="group" aria-label="Temporizador">
            {[0, 5, 15, 30, 60, 120].map(m =>
              <button key={m} className={form.delayMin === m ? 'chip active' : 'chip'}
                aria-pressed={form.delayMin === m}
                onClick={() => setForm({ ...form, delayMin: m })}>{m === 0 ? 'Ahora' : m < 60 ? `${m} min` : `${m / 60} h`}</button>)}
          </div>
          <label>Minutos exactos
            <input type="number" min="0" max="1440" value={form.delayMin}
              onChange={e => setForm({ ...form, delayMin: Number(e.target.value) })} /></label>
          <div className="grid actions">
            {ACTIONS.map(([action, label, icon]) =>
              <button key={action} className={`action ${action}`}
                onClick={() => setConfirming(confirming === action ? null : action)}>
                <span aria-hidden="true">{icon}</span>{label}
                <small>{form.delayMin ? `en ${form.delayMin} min` : 'ahora'}</small>
              </button>)}
          </div>
          {confirming && <div className="confirm" role="alertdialog" aria-label="Confirmar acción">
            <p>¿Seguro? Se va a <strong>{ACTIONS.find(a => a[0] === confirming)?.[1].toLowerCase()}</strong> el PC
              {form.delayMin ? ` dentro de ${form.delayMin} minutos` : ' ahora'}.</p>
            <div className="row">
              <HoldButton label="Sí, hazlo" onDone={() => power(confirming)}/>
              <button className="ghost" onClick={() => setConfirming(null)}>Mejor no</button>
            </div>
          </div>}
        </section>
              </>}

      {view === 'archivos' && <section className="card">
        <div className="row"><input aria-label="Buscar archivos" placeholder="🔎 Buscar en todo tu PC…" value={form.search} onChange={e => setForm({ ...form, search: e.target.value })} />
        <button className="primary" onClick={async () => { try { setSearchRes((await api('/api/files/search?q=' + encodeURIComponent(form.search))).results) } catch (e: any) { toast(e.message) } }}>Buscar</button></div>
        {searchRes.map((r: any) => <div className="line" key={r.path}><span className="proc">{r.is_dir ? '📁' : '📄'} {r.path}</span>
          {r.is_dir ? <button className="ghost" onClick={() => { setPath(r.path); setSearchRes([]) }}>Abrir</button>
          : <a className="ghost" href={`/api/files/download?path=${encodeURIComponent(r.path)}`}>Descargar</a>}</div>)}
        <nav className="crumbs" aria-label="Ruta">
          <button className="ghost" onClick={() => setPath('')}>Inicio</button>
          {crumbs.map((c, i) =>
            <span key={i}>› <button className="ghost" onClick={() => setPath(crumbs.slice(0, i + 1).join('/'))}>{c}</button></span>)}
        </nav>
        <div className="files">
          {files?.entries?.map((e: any) =>
            e.is_dir
              ? <button key={e.name} className="file" onClick={() => setPath(path ? `${path}/${e.name}` : e.name)}>
                  <span aria-hidden="true">📁</span><span>{e.name}</span></button>
              : <a key={e.name} className="file" href={`/api/files/download?path=${encodeURIComponent(path ? `${path}/${e.name}` : e.name)}`}>
                  <span aria-hidden="true">📄</span><span>{e.name}</span><small>{gb(e.size)}</small></a>)}
          {files?.entries?.length === 0 && <p className="empty">Carpeta vacía.</p>}
        </div>
        <label className="upload">⬆ Subir archivo aquí
          <input type="file" onChange={async ev => {
            const f = ev.target.files?.[0]; if (!f) return
            const fd = new FormData(); fd.append('file', f)
            const r = await fetch(`/api/files/upload?path=${encodeURIComponent(path)}`, { method: 'POST', body: fd })
            toast(r.ok ? `${f.name} subido` : 'No se pudo subir'); refresh()
          }} />
        </label>
      </section>}

      {view === 'programas' && <>
        <section className="grid progs">
          {programs.map(p =>
            <button key={p.id} className="card prog" onClick={async () => {
              await api(`/api/programs/${p.id}/launch`, { method: 'POST' }); toast(p.name + ' abierto en tu PC')
            }}><ProgIcon name={p.name}/>
              <strong>{p.name}</strong><small>Pulsa para abrir</small></button>)}
            {programs.map(p=><button key={'d'+p.id} className="ghost" onClick={async()=>{if(confirm('¿Borrar '+p.name+' de MiPC?')){await api('/api/programs/'+p.id,{method:'DELETE'});refresh()}}}>Borrar {p.name}</button>)}
          {programs.length === 0 && <p className="empty">Aún no hay programas. Añade el primero abajo.</p>}
        </section>
        <section className="card"><h2>Añadir programa</h2>
          <label>Nombre
            <input placeholder="Ej. Spotify" value={form.progName}
              onChange={e => setForm({ ...form, progName: e.target.value })} /></label>
          <label>Ruta del programa en tu PC
            <input placeholder="C:\…\Spotify.exe" value={form.progCmd}
              onChange={e => setForm({ ...form, progCmd: e.target.value })} /></label>
          <button className="primary" onClick={async () => {
            try {
              await api('/api/programs', { method: 'POST', body: JSON.stringify({ name: form.progName, command: form.progCmd }) })
              toast('Programa añadido'); refresh()
            } catch (e: any) { toast(e.message) }
          }}>Añadir</button>
          <small className="fine">Solo se puede abrir lo que tú configures aquí. Nada de comandos arbitrarios.</small>
        </section>
      </>}

      {view === 'mas' && <>
        <section className="card"><h2>🖥️ Mi PC</h2><p className="empty">{state.hostname} · MAC {state.mac||form.mac||'sin guardar'}</p><button className="primary" onClick={async()=>{setOnb(await api('/api/onboard'));setShowOnb(true)}}>Editar nombre, MAC, carpetas y programas</button><p className="empty">📱 En el móvil instala MiPC como app: menú del navegador → «Añadir a pantalla de inicio». El .exe es solo para Windows.</p></section>
        <VoiceControl programs={programs} toast={toast} setView={setView} media={media} powerReq={powerReq}/>
        <section className="card"><h2>✨ Extras</h2>
          <div className="chips">
            <button className="chip" onClick={async()=>{try{const r=await api('/api/memory/reduct',{method:'POST'});setMem(r);toast(`RAM ${r.before_mb} MB → ${r.after_mb} MB`)}catch(e:any){toast(e.message)}}}>🧹 Liberar memoria RAM</button>
            <button className="chip" onClick={async()=>{await media('play_pause');await media('brightness',25);toast('🎬 Modo cine: play + brillo bajo')}}>🎬 Modo cine</button>
            <button className="chip" onClick={async()=>{await api('/api/away',{method:'POST'});setView('energia');toast('🏠 Estoy fuera: bloquea o apaga con temporizador')}}>🏠 Estoy fuera</button>
            <button className="chip" onClick={async()=>{try{await api('/api/discord/share',{method:'POST',body:JSON.stringify({kind:'status'})});toast('💬 Estado en Discord ✓')}catch(e:any){toast(e.message)}}}>💬 Discord un toque</button>
          </div>
          {mem&&<p className="empty">Memoria: <strong>{mem.before_mb} MB → {mem.after_mb} MB</strong> ({mem.freed_mb>=0?'−':'+'}{Math.abs(mem.freed_mb)} MB). {mem.note}. Sin cerrar ningún proceso.</p>}
          {status?.cpu_percent>90&&<p className="msg">⚠️ CPU al {status.cpu_percent.toFixed(0)}%: tu PC va caliente/cargado.</p>}
          {pending&&<p className="msg">⏰ Aviso: hay una acción de energía programada ({pending.action}).</p>}
          <label>Color de la app</label>
          <div className="chips">{[['#22d3ee','Cian'],['#a78bfa','Violeta'],['#34d399','Verde'],['#fb7185','Rosa'],['#fbbf24','Ámbar']].map(([c,n])=>
            <button key={c} className="chip" aria-pressed={accent===c} onClick={()=>setAccent(c)}><i className="swatch" style={{background:c}}/>{n}</button>)}</div>
        </section>
        <section className="card"><h2>📱 Conectar otro móvil (QR)</h2>
          <p className="empty">Escanea este QR con el otro móvil para abrir MiPC. Tendrá que iniciar sesión con tu contraseña (y tu código 2FA solo si lo tienes activado).</p>
          {qr?<img src={qr} alt="QR para conectar a MiPC" width={220} height={220}/>:<button className="primary" onClick={async()=>setQr(await QRCode.toDataURL(location.href,{width:440,margin:2}))}>Mostrar QR</button>}
        </section>
        <section className="card"><h2>🧩 Widget de estado</h2>
          {widget?<p className="empty">{widget.hostname} · CPU {Number(widget.cpu).toFixed(0)}% · RAM {Number(widget.ram_percent).toFixed(0)}% · encendido {Math.floor(widget.uptime_secs/3600)} h{widget.pending?` · ⏰ ${widget.pending}`:''}</p>:<p className="empty">Cargando…</p>}
          {alerts.map((a:any,i:number)=><p className="msg" key={i}>⚠️ {a.message}</p>)}
          <button className="ghost" onClick={async()=>{if('Notification' in window){await Notification.requestPermission();toast('Avisos de calor/descarga activados en este móvil')}}}>Activar avisos en este móvil</button>
        </section>
        <section className="card"><h2>💾 Copia de configuración</h2>
          <p className="empty">Guarda nombre, MAC, carpetas y programas. Sin contraseña, sin 2FA y sin webhook.</p>
          <div className="row">
            <button className="primary" onClick={async()=>{const r=await api('/api/config/export');const a=document.createElement('a');a.href=URL.createObjectURL(new Blob([JSON.stringify(r,null,2)],{type:'application/json'}));a.download='mipc-config.json';a.click();toast('Copia descargada ✓')}}>Descargar copia</button>
            <label className="ghost">Restaurar copia<input type="file" accept="application/json" hidden onChange={async e=>{const f=e.target.files?.[0];if(!f)return;try{await api('/api/config/import',{method:'POST',body:await f.text()});toast('Configuración restaurada ✓');refresh()}catch(err:any){toast(err.message)}}}/></label>
          </div>
        </section>
        <section className="card"><h2>🔑 Doble factor (2FA) — opcional</h2>
          {state.two_factor_required ? <>
            <p className="empty">Activado: al entrar pedirás contraseña + código de tu app de autenticación.</p>
            <label>Tu contraseña para desactivarlo<input type="password" autoComplete="current-password" value={faPass} onChange={e=>setFaPass(e.target.value)}/></label>
            <button className="ghost" onClick={async()=>{try{await api('/api/auth/2fa/disable',{method:'POST',body:JSON.stringify({password:faPass})});setFaPass('');toast('2FA desactivado: desde ahora solo contraseña ✓');refresh()}catch(e:any){toast(e.message)}}}>Desactivar 2FA</button>
          </> : <>
            <p className="empty">Desactivado: entras solo con tu contraseña. Actívalo si quieres un código extra de tu app de autenticación.</p>
            {!faSecret && <button className="primary" onClick={async()=>{try{const r=await api('/api/auth/2fa/enable',{method:'POST'});setFaSecret(r);setFaQr(await QRCode.toDataURL(r.otpauth,{width:440,margin:2}))}catch(e:any){toast(e.message)}}}>Activar 2FA</button>}
            {faSecret && <>
              <p className="empty">Escanea el QR (o añade el secreto a mano) en tu app de autenticación y escribe el código para confirmar:</p>
              <img src={faQr} alt="QR del secreto 2FA" width={220} height={220}/>
              <p className="empty">Secreto: <code>{faSecret.totp_secret}</code></p>
              <label>Código de 6 dígitos<input inputMode="numeric" autoComplete="one-time-code" value={faCode} onChange={e=>setFaCode(e.target.value)}/></label>
              <button className="primary" onClick={async()=>{try{await api('/api/auth/2fa/confirm',{method:'POST',body:JSON.stringify({code:faCode})});setFaSecret(null);setFaCode('');setFaQr('');toast('2FA activado ✓');refresh()}catch(e:any){toast(e.message)}}}>Confirmar y activar</button>
              <button className="ghost" onClick={()=>{setFaSecret(null);setFaCode('');setFaQr('')}}>Cancelar</button>
            </>}
          </>}
        </section>
        <section className="card"><h2>💬 Compartir en Discord</h2>
          <p className="empty">Pega tu webhook de Discord (Ajustes del canal → Integraciones → Webhooks). Solo tú lo configuras; no va en el código.</p>
          <label>Webhook<input type="password" placeholder="https://discord.com/api/webhooks/…" value={form.webhook} onChange={e=>setForm({...form,webhook:e.target.value})}/></label>
          <div className="row">
            <button className="ghost" onClick={async()=>{try{await api('/api/discord/config',{method:'POST',body:JSON.stringify({webhook:form.webhook})});toast('Webhook guardado ✓')}catch(e:any){toast(e.message)}}}>Guardar webhook</button>
            <button className="primary" onClick={async()=>{try{await api('/api/discord/share',{method:'POST',body:JSON.stringify({kind:'status'})});toast('Estado enviado a Discord ✓')}catch(e:any){toast(e.message)}}}>Compartir estado</button>
            <button className="primary" onClick={async()=>{try{await api('/api/discord/share',{method:'POST',body:JSON.stringify({kind:'screenshot'})});toast('Captura enviada a Discord ✓')}catch(e:any){toast(e.message)}}}>Compartir captura</button>
          </div>
          <small className="fine">⚠️ Quien tenga el webhook puede publicar en ese canal. No lo compartas.</small>
        </section>
        <section className="card"><h2>🔐 Desbloquear Windows desde fuera</h2>
          <p className="empty">MiPC <strong>nunca guarda tu contraseña de Windows</strong>: guardarla sería un agujero de seguridad enorme.</p>
          <ol className="empty">
            <li>Enciende el PC con Wake on LAN (Energía).</li>
            <li>Entra a MiPC con tu contraseña: ya controlas energía, archivos y programas sin desbloquear Windows.</li>
            <li>Si necesitas el escritorio desbloqueado, usa Windows Hello/PIN en persona, o activa en Windows el inicio de sesión automático solo si tu PC está en un sitio seguro (Configuración → Cuentas → Opciones de inicio de sesión). MiPC no lo automatiza por ti.</li>
          </ol>
          <small className="fine">Bloquear sí puedes desde Energía, con confirmación manteniendo pulsado.</small>
        </section>
        <section className="card"><h2>⭐ Atajos rápidos</h2>
          <div className="chips">
            <button className="chip" onClick={() => setView('energia')}>⏻ Apagar en 30 min</button>
            <button className="chip" onClick={() => media('play_pause')}>⏯ Play / Pausa</button>
            <button className="chip" onClick={() => media('mute')}>🔇 Silencio</button>
            <button className="chip" onClick={() => setView('panel')}>📸 Captura</button>
            {programs.filter(p => favs.includes(p.id)).map(p => <button key={p.id} className="chip" onClick={async () => { await api(`/api/programs/${p.id}/launch`, { method: 'POST' }); toast(p.name + ' abierto') }}><ProgIcon name={p.name}/> {p.name}</button>)}
          </div>
          <small className="fine">Marca programas como favoritos en Programas con ☆.</small>
          <div className="chips">{programs.map(p => <button key={p.id} className="chip" aria-pressed={favs.includes(p.id)} onClick={() => toggleFav(p.id)}>{favs.includes(p.id) ? '⭐' : '☆'} {p.name}</button>)}</div>
        </section>
        <section className="card"><h2>🔊 Volumen y música</h2>
          <div className="chips">
            <button className="chip" onClick={() => media('volume_down')}>🔉 −</button>
            <button className="chip" onClick={() => media('volume_up')}>🔊 +</button>
            <button className="chip" onClick={() => media('mute')}>🔇</button>
            <button className="chip" onClick={() => media('prev')}>⏮</button>
            <button className="chip" onClick={() => media('play_pause')}>⏯</button>
            <button className="chip" onClick={() => media('next')}>⏭</button>
          </div>
          <label>Brillo {form.bright}%<input type="range" min="0" max="100" value={form.bright} onChange={e => setForm({ ...form, bright: Number(e.target.value) })} /></label>
          <button className="primary" onClick={() => media('brightness', form.bright)}>Aplicar brillo</button>
        </section>
        <section className="card"><h2>📋 Portapapeles compartido</h2>
          <label>Texto<textarea rows={3} value={form.clip} onChange={e => setForm({ ...form, clip: e.target.value })} placeholder="Pega aquí y aparecerá en tu PC…" /></label>
          <div className="row">
            <button className="primary" onClick={async () => { const r = await api('/api/clipboard', { method: 'POST', body: JSON.stringify({ text: form.clip }) }); toast(r.os_clipboard ? 'Copiado en tu PC ✓' : 'Guardado en MiPC') }}>Enviar al PC</button>
            <button className="ghost" onClick={async () => { const r = await api('/api/clipboard'); setForm({ ...form, clip: r.text }); try { await navigator.clipboard.writeText(r.text); toast('Copiado en tu móvil ✓') } catch { toast('Texto recuperado') } }}>Traer del PC</button>
          </div>
        </section>
        <section className="card"><h2>🔗 Abrir enlace en el PC</h2>
          <label>Enlace<input placeholder="https://…" value={form.link} onChange={e => setForm({ ...form, link: e.target.value })} /></label>
          <button className="primary" onClick={async () => { try { await api('/api/open-url', { method: 'POST', body: JSON.stringify({ url: form.link }) }); toast('Abierto en tu PC') } catch (e: any) { toast(e.message) } }}>Abrir en el PC</button>
        </section>
        <section className="card"><h2>🔔 Notificación al PC</h2>
          <label>Título<input value={form.noteTitle} onChange={e => setForm({ ...form, noteTitle: e.target.value })} placeholder="Ej. Cena lista" /></label>
          <label>Mensaje<input value={form.noteBody} onChange={e => setForm({ ...form, noteBody: e.target.value })} /></label>
          <button className="primary" onClick={async () => { const r = await api('/api/notify', { method: 'POST', body: JSON.stringify({ title: form.noteTitle, body: form.noteBody }) }); toast(r.os_notification ? 'Notificación enviada ✓' : 'Guardada en MiPC'); setNotes((await api('/api/notifications')).entries) }}>Enviar</button>
          {notes.slice(0, 5).map((n: any, i: number) => <div className="line" key={i}><span className="proc">{n.title}</span><small>{n.body}</small></div>)}
        </section>
      </>}

      {view === 'actividad' && <section className="card"><h2>Registro</h2>
        <div className="timeline">
          {log.slice(0, 30).map((l, i) =>
            <div className="line" key={i}><span className="dot" aria-hidden="true" />
              <span className="proc">{l.event}</span>
              <small>{new Date(l.time * 1000).toLocaleString('es-ES')} · {l.detail}</small></div>)}
          {log.length === 0 && <p className="empty">Sin actividad todavía.</p>}
        </div>
        <button className="ghost danger-ghost" onClick={async () => {
          await api('/api/sessions/revoke', { method: 'POST' }); refresh()
        }}>Cerrar todas las sesiones</button>
      </section>}
      </div>
    </main>

    <nav className="bottomnav" aria-label="Secciones">
      {NAV.map(([v, label, icon]) =>
        <button key={v} className={view === v ? 'active' : ''} aria-current={view === v ? 'page' : undefined}
          onClick={() => setView(v)}><span aria-hidden="true">{icon}</span><small>{label}</small></button>)}
    </nav>
  </div>
}

if ('serviceWorker' in navigator) navigator.serviceWorker.register('/sw.js').catch(() => {})
createRoot(document.getElementById('root')!).render(<React.StrictMode><App /></React.StrictMode>)

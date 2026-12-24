import sys,subprocess,re,numpy as np,soundfile as sf,io
B=[(30,60),(60,120),(120,250),(250,500),(500,1000),(1000,2000),(2000,4000),(4000,8000),(8000,16000)]
print(f"{'':14s} LUFS  LRA  TP  | "+' '.join(f'{a:>5d}' for a,_ in B)+' | width quietest5s')
for f in sys.argv[1:]:
    e=subprocess.run(['ffmpeg','-nostats','-i',f,'-af','ebur128=peak=true','-f','null','-'],capture_output=True,text=True).stderr.split('Summary')[-1]
    g=lambda k: re.search(k+r':\s+(-?[\d.]+)',e)[1]
    raw=subprocess.run(['ffmpeg','-v','error','-i',f,'-f','f32le','-ar','44100','-ac','2','-'],capture_output=True).stdout; x=np.frombuffer(raw,np.float32).reshape(-1,2)
    m=x.mean(1); n=8192; k=len(m)//n; P=(np.abs(np.fft.rfft(m[:k*n].reshape(k,n)*np.hanning(n)))**2).mean(0); fr=np.fft.rfftfreq(n,1/44100)
    b=[10*np.log10(P[(fr>=a)&(fr<c)].sum()+1e-12) for a,c in B]; b=np.array(b)-10*np.log10(P.sum()); w=np.sqrt(np.mean((x[:,0]-x[:,1])**2)/np.mean((x[:,0]+x[:,1])**2))
    q=len(m)//(5*44100); r=20*np.log10(np.sqrt((m[:q*5*44100].reshape(q,-1)**2).mean(1))+1e-9)
    print(f"{f.split('/')[-1][:14]:14s} {g('I'):>5s} {g('LRA'):>4s} {g('Peak'):>5s} | "+' '.join(f'{v:5.1f}' for v in b)+f' | {w:.2f} '+' '.join(f'{v:.0f}' for v in r))

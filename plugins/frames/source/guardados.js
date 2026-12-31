/* Aros: siempre redondos y finos, nada sobresale. frame(p) usa r, u y a. */
const REALES=[
['titanio','Titanio','Metal torneado: la luz gira en abanico, como en la esfera de un reloj.','#17181b',`
void frame(vec2 p){float l=.92+((n3(vec3(r*420.,a*.6,1.))-.5)*.35+(n3(vec3(r*170.,a*.3,4.))-.5)*.25)*ss(.016,.006,PX);vec3 c=vec3(.66,.64,.62)*abanico(T*.45)*l*1.15;over(c,ed(1.105,.068));hilo(1.036,.013,vec3(.92,.92,.95));hilo(1.176,.013,vec3(.92,.92,.95));}`],
['oro','Oro','Un anillo de oro pulido y otro finísimo por fuera, con reflejos que se deslizan.','#1a1610',`
void frame(vec2 p){float x;vec3 n=tor(1.085,.062,x);vec3 f=vec3(1.05,.66,.24);vec3 c=env(refl(n))*f*1.15+f*f*.12;c+=f*.55*pow(abs(cos(a-T*.4)),40.)*(1.-x*x);over(c,ed(1.085,.062));hilo(1.196,.012,f);}`],
['cristal','Cristal','Vidrio transparente que curva la luz, con un destello que lo recorre.','#101a22',`
void frame(vec2 p){float R=1.105,w=.085,x;vec3 n=tor(R,w,x);float e=ed(R,w);over(vec3(.10,.22,.34),e*.42);
 float g=T*.4;for(int k=0;k<3;k++){float o=float(k)*.09-.09;vec3 q=vec3(k==0,k==1,k==2);float c1=pow(sat(dot(u,vec2(sin(g),-cos(g)))),3.),c2=pow(sat(dot(u,vec2(-sin(g),cos(g)))),5.);glow(q*(ss(.24,.0,abs(x+.45+o))*c1*1.1+ss(.18,.0,abs(x-.50-o))*c2*.6)*e);}
 vec3 c=env(refl(n));glow(c*(.05+.9*pow(1.-n.z,2.))*e*.8);float s=dan(a,-T*.8);glow(vec3(.8,.95,1.1)*exp(-s*s*7.)*ss(1.,.1,abs(x))*.45*e);vidrio(R,w,1.);}`],
['holo','Holográfico','Una lámina iridiscente que cambia de color según gira la luz.','#16141c',`
void frame(vec2 p){float x=(r-1.105)/.072;float ph=a/TAU*2.+.30*sin(a*2.+T*.5)+x*.16+T*.09+.18*fb3(vec3(u*2.,T*.12));vec3 c=.5+.5*cos(TAU*(ph+vec3(0,.33,.67)));c=mix(vec3(dot(c,vec3(.33))),c,.72);
 c=c*c*(.30+.95*abanico(T*.35))+.07+vec3(.5)*pow(abs(cos(a-T*.35)),30.);over(c,ed(1.105,.072));hilo(1.182,.009,vec3(.9));hilo(1.030,.009,vec3(.9));}`],
['aurora','Aurora','Luz verde y violeta que fluye suave por dentro del aro.','#08171a',`
void frame(vec2 p){float R=1.105,w=.075,x;tor(R,w,x);float e=ed(R,w);float k=.5+.5*sin(a+T*.35+.5*sin(a*2.-T*.22)),m=.5+.5*sin(a*2.-T*.27+1.3+.4*sin(a+T*.3));vec3 c=mix(vec3(.004,.42,.20),vec3(.01,.16,.55),k);c=mix(c,vec3(.30,.03,.58),m*m*.75);
 float v=fb3(vec3(rot(T*.12)*u*2.6,T*.14+x*.25));c*=.30+1.25*ss(.30,.70,v);c*=.55+.6*(1.-x*x);over(c,e);glow(c*.16*exp(-abs(r-R)*13.)*(1.-e));vidrio(R,w,.45);}`],
['neon','Neón','Un hilo de luz violeta y cian, con un pulso que da la vuelta.','#0f0b18',`
void frame(vec2 p){float R=1.10;over(vec3(.010,.009,.016),ed(R,.055)*.92);float ch=ss(.012,.024,PX);if(ch<.9){hilo(1.158,.007,vec3(.35,.34,.42));hilo(1.042,.007,vec3(.35,.34,.42));}vec3 c=mix(vec3(.62,.05,1.7),vec3(.02,.75,1.7),.5+.5*sin(a+T*.5));float s=mod(a+T*1.1,TAU)/TAU;float b=.72+.9*pow(s,7.);float d=abs(r-R);
 glow(c*b*(.0065/(d+.012)*ss(.26,.0,d)));over(c*(.6+.5*ch)+vec3(1.25)*b*(1.-.88*ch),sat((fi(.013)-d)/PX+.5));}`],
['cometa','Cometa','Una estela de luz recorre un carril casi invisible.','#0a1119',`
void frame(vec2 p){float R=1.10,d=abs(r-R);over(vec3(.16,.19,.23)*.5,sat((fi(.006)-d)/PX+.5)*.75);float s=mod(a+T*1.25,TAU)/TAU;float k=1.-s;float tl=exp(-k*4.2);float w=.006+.024*tl;vec3 c=mix(vec3(.03,.22,1.),vec3(.45,.95,1.6),tl);
 float m=sat((fi(w)-d)/PX+.5);over(c*(.3+1.6*tl)+vec3(1.4)*pow(tl,8.),m*sat(tl*1.5));glow(c*tl*tl*.0060/(d+.016)*ss(.2,.0,d));vec2 h=vec2(cos(-T*1.25),sin(-T*1.25))*R;float q=length(p-h);over(vec3(1.7,1.8,1.9),sat((.031-q)/PX+.5));glow(vec3(.35,.8,1.6)*.0016/(q*q+.003)*ss(.28,.0,q));}`],
['plasma','Plasma','Filamentos eléctricos encerrados en un tubo de vidrio.','#0c0a1b',`
void frame(vec2 p){float R=1.11,w=.086,x;tor(R,w,x);float e=ed(R,w);over(vec3(.010,.007,.030),e*.95);for(int i=0;i<3;i++){float f=float(i);vec2 v=rot(T*(.22+.12*f)*(mod(f,2.)<.5?1.:-1.))*u;float y=(fbm(vec3(v*3.2,T*.7+f*7.))-.47)*2.5;float d=abs(x-y);float b=.12+1.25*ss(.35,.72,n3(vec3(v*1.8,T*.9+f*3.)));vec3 c=mix(vec3(.10,.16,1.3),vec3(.65,.08,1.3),f/2.);glow((c*.022/(d+.05)+vec3(.9,.85,1.2)*ss(.085,.0,d))*b*e*ss(1.,.72,abs(x)));}
 glow(vec3(.22,.12,.9)*.07*exp(-abs(r-R)*12.)*(1.-e));vidrio(R,w,.7);}`],
['lava','Lava','Roca fundida que corre despacio dentro del aro.','#1a0e09',`
void frame(vec2 p){float R=1.11,w=.082,x;tor(R,w,x);float e=ed(R,w);vec2 v=rot(-T*.10)*u;float o=fb3(vec3(v*2.4,T*.06)),n=n3(vec3(v*4.2+o*1.3,x*.35+T*.08)),n2=n3(vec3(v*8.-o*1.6,x*.5-T*.07));float k=pow(1.-abs(n*2.-1.),5.)+.45*pow(1.-abs(n2*2.-1.),7.);k*=.35+1.1*ss(.35,.65,o);
 vec3 c=vec3(.016,.007,.006)+vec3(.12,.008,.002)*ss(.3,.7,o)+vec3(.85,.075,.005)*k+vec3(.75,.33,.04)*k*k*k;c*=.45+.65*(1.-x*x);over(c,e);glow(vec3(1.1,.12,.01)*.09*exp(-abs(r-R)*12.)*(1.-e));vidrio(R,w,.5);}`],
['oceano','Océano','Agua profunda con vetas de luz y burbujas muy finas.','#07151e',`
void frame(vec2 p){float R=1.11,w=.082,x;tor(R,w,x);float e=ed(R,w);vec2 v=rot(T*.08)*u;float o=fb3(vec3(v*1.8,T*.13+x*.15));float k=1.-abs(n3(vec3(v*5.+o*2.6,x*.7+T*.3))*2.-1.);vec3 c=mix(vec3(.001,.014,.055),vec3(.003,.085,.19),ss(.32,.68,o));c+=vec3(.03,.36,.48)*pow(k,8.)*(.25+.9*ss(.4,.65,o));float s=dan(a,-T*.5);c+=vec3(.01,.12,.17)*exp(-s*s*1.6);c*=.45+.65*(1.-x*x);over(c,e*.98);
 float cell=a/TAU*36.+T*.4,id=mod(floor(cell),36.);vec2 b=vec2((fract(cell)-.5)*TAU/36.*R,(r-R)-(h1(id)-.5)*w);float bd=length(b),br=.005+.006*h1(id+7.);glow(vec3(.5,.9,1.)*ss(.004+PX*.5,.0,abs(bd-br))*.45*step(.6,h1(id+3.))*e);vidrio(R,w,.8);}`],
['galaxia','Galaxia','Una nebulosa con estrellas que titilan, dentro del aro.','#0e0a1a',`
void frame(vec2 p){float R=1.11,w=.086,x;tor(R,w,x);float e=ed(R,w);vec2 v=rot(-T*.07)*u*r;float o=fbm(vec3(v*1.9,T*.05)),m=fbm(vec3(v*3.6+o*1.8,3.+T*.04));vec3 c=mix(vec3(.018,.026,.20),vec3(.26,.018,.30),ss(.38,.62,o));c=mix(c,vec3(.02,.17,.36),ss(.50,.68,m)*.55);c*=.10+1.7*pow(ss(.32,.74,m),1.6);c+=vec3(.55,.30,.40)*pow(ss(.56,.80,m),3.);c*=.5+.6*(1.-x*x);over(c+vec3(.004,.003,.012),e*.98);
 vec2 g=v*30.,i=floor(g),f=fract(g)-.5;float h=h2(i);glow(vec3(1.2,1.25,1.5)*step(.74,h)*ss(.15,.0,length(f-(h22(i)-.5)*.6))*(.25+.75*pow(.5+.5*sin(T*1.8+h*900.),2.))*e);vidrio(R,w,.55);}`],
['obsidiana','Obsidiana','Piedra negra muy pulida con un filo de luz violeta.','#111015',`
void frame(vec2 p){float R=1.108,w=.078,x;vec3 n=tor(R,w,x);vec3 c=vec3(.006,.006,.009)+env(refl(n))*(.045+.75*pow(1.-n.z,2.6));float s=.55+.45*sin(a-T*.6);c+=vec3(.38,.06,1.2)*pow(sat(-x),3.)*(.35+1.5*s);c+=vec3(.05,.25,1.)*pow(sat(x),5.)*(1.-s)*.6;over(c,ed(R,w));glow(vec3(.40,.08,1.4)*(.25+s)*ss(.008+PX*1.6,.0,abs(r-1.022))*.9);}`],
['perla','Perla','Nácar blanco y suave, con reflejos rosas y azulados.','#1d1b1f',`
void frame(vec2 p){float R=1.105,w=.078,x;vec3 n=tor(R,w,x);float ph=n.y*.55+a/TAU*2.+.35*fb3(vec3(u*2.2,T*.1))+T*.05;vec3 ir=.5+.5*cos(TAU*(ph+vec3(0,.30,.62)));vec3 al=mix(vec3(.80,.77,.76),ir,.20);float df=sat(dot(n,normalize(vec3(-.4,.75,.65))));vec3 c=al*(.20+.72*df)+ir*pow(1.-n.z,2.)*.28+env(refl(n))*.10;over(c,ed(R,w));}`],
['eclipse','Eclipse','Una corona tenue y un punto de sol que asoma por el borde.','#0a0a0d',`
void frame(vec2 p){float d=max(r-1.,0.),o=ss(1.-PX,1.+PX,r);float n=fbm(vec3(u*3.,T*.06)),m=fbm(vec3(u*13.,r*1.3-T*.04));glow(vec3(1.15,1.02,.86)*(.030/(d+.030))*exp(-d*7.5)*(.45+.55*n+.65*m)*o*.95);glow(vec3(1.6,1.3,1.05)*sat((fi(.008)-abs(r-1.008-PX*.3))/PX+.5));float b=.8-T*.22;vec2 q=p-vec2(cos(b),sin(b))*1.008;float l=length(q);glow(vec3(1.6,1.45,1.25)*(.0022/(l*l+.0022)+.007/(l+.03))*ss(.36,.0,l)*.8);}`],
['orbitas','Órbitas','Dos hilos de acero y dos esferas que giran en sentido contrario.','#121418',`
void bola(vec2 p,float R,float b,vec3 f,vec3 g){vec2 q=p-vec2(cos(b),sin(b))*R;float s=max(.040,PX*1.9),d=length(q);glow(g*.0009/(d*d+.0022)*ss(.2,.0,d));vec2 v=q/s;float z=1.-dot(v,v);if(z>-.3){vec3 n=vec3(v,sqrt(max(z,0.)));over(env(refl(n))*f+f*.22+g*.25*(1.-n.z),sat((s-d)/PX+.5));}}
void frame(vec2 p){float b=T*.9,c=-T*.62+2.;hilo(1.075,.009,vec3(.75,.77,.82));hilo(1.190,.009,vec3(.75,.77,.82));float s=mod(b-a,TAU)/TAU,z=mod(a-c,TAU)/TAU;glow(vec3(1.4,.62,.12)*exp(-s*6.)*sat((fi(.011)-abs(r-1.075))/PX+.5));glow(vec3(.12,.62,1.5)*exp(-z*6.)*sat((fi(.011)-abs(r-1.190))/PX+.5));bola(p,1.075,b,vec3(1.05,.68,.28),vec3(1.4,.55,.1));bola(p,1.190,c,vec3(.75,.86,1.),vec3(.1,.55,1.4));}`],
['crono','Cronógrafo','Bisel de cerámica negra: las marcas se encienden al paso del segundero.','#131416',`
void frame(vec2 p){float R=1.105,w=.075,x=(r-R)/w;vec3 c=vec3(.010,.010,.012)+vec3(.13,.14,.16)*abanico(T*.18)*.55;over(c,ed(R,w));float h=PI/2.-T*.55;for(int k=0;k<2;k++){float N=k==0?60.:12.;float q=(fract(a/TAU*N+.5)-.5)*TAU/N*R,id=floor(a/TAU*N+.5)*TAU/N;float hw=k==0?.0055:.012,l=k==0?.028:.048;float m=(k==0&&PX>.02?0.:1.)*sat((fi(hw)-abs(q))/PX+.5)*sat((l-abs(r-R-(k==0?.018:.0)))/PX+.5);float lag=mod(id-h,TAU)/TAU;float b=exp(-lag*9.);over(mix(vec3(.42,.43,.45),vec3(2.2,.55,.04),b)*(1.+b),m);}
 hilo(1.187,.014,vec3(.90,.91,.94));hilo(1.024,.009,vec3(.90,.91,.94));vec2 q=p-vec2(cos(h),sin(h))*R;float d=length(q);glow(vec3(1.6,.32,.02)*.0007/(d*d+.0018)*ss(.18,.0,d));over(vec3(2.2,.62,.06),sat((max(.026,PX*1.7)-d)/PX+.5));}`],
['diamantes','Diamantes','Una sola fila de brillantes pequeños que destellan por turnos.','#14161b',`
void frame(vec2 p){float R=1.105,N=PX>.02?30.:44.;over(vec3(.05,.053,.06),ed(R,.078));float k=a/TAU*N+T*.12,id=mod(floor(k),N);vec2 q=vec2((fract(k)-.5)*TAU/N*R,r-R)/.066;float l=length(q);float th=atan(q.y,q.x)/TAU*8.+h1(id)*8.,s=floor(th);float z=step(.46,l),hh=h1(mod(s,8.)+z*11.+id*5.);vec3 n=normalize(vec3(vec2(cos((s+.5)/8.*TAU),sin((s+.5)/8.*TAU))*.75*z,1.));
 vec3 c=vec3(.10,.115,.14)+env(normalize(vec3((vec2(hh,h1(hh*77.))-.5)*2.2+n.xy*.5,.6)))*.55+vec3(.35,.38,.42)*(1.-z);float tw=pow(sat(.5+.5*sin(T*1.5+h1(id+3.)*TAU+hh*1.6)),12.);c+=mix(vec3(1.8),1.2+1.2*cos(TAU*(hh+vec3(0,.33,.67))),.35)*tw*1.4;c*=ss(1.05,.75,l)*.55+.45;over(c,sat((1.-l)*.066/PX+.5));
 float g=pow(sat(.5+.5*sin(T*1.5+h1(id+3.)*TAU)),40.);glow(vec3(1.2,1.25,1.4)*g*(.05/(abs(q.x)+.06)*exp(-abs(q.y)*2.6)+.05/(abs(q.y)+.06)*exp(-abs(q.x)*2.6))*.6);hilo(1.186,.010,vec3(.92,.93,.96));hilo(1.024,.010,vec3(.92,.93,.96));}`],
['carbono','Carbono','Fibra trenzada bajo laca y una línea roja que se ilumina al girar.','#161417',`
void frame(vec2 p){float R=1.112,w=.074,x=(r-R)/w;const float N=88.;vec2 g=vec2(a/TAU*N,(r-R)/(TAU*R/N)+.5);vec2 i=floor(g),f=fract(g)-.5;float t=mod(i.x+i.y,2.)<1.?1.:0.;float b=t>.5?cos(f.x*2.4):cos(f.y*2.4);float li=t>.5?abanico(T*.3):abanico(T*.3+1.57);vec3 c=vec3(.040,.041,.046)*(.45+.75*li)*(.35+.85*b);
 c+=vec3(.30)*pow(abs(cos(a-1.9-T*.12)),40.)*ss(.9,.1,abs(x-.2))*.35;over(c,ed(R,w));hilo(1.191,.009,vec3(.42,.43,.46));
 float s=mod(a+T*.9,TAU)/TAU;vec3 rd=vec3(1.5,.020,.028)*(.30+1.7*pow(s,5.));float d=abs(r-1.026);over(rd,sat((.010-d)/PX+.5));glow(rd*.0018/(d+.012)*ss(.12,.0,d)*step(1.,r+.03));}`],
['opalo','Ópalo','Piedra lechosa con chispas de color que aparecen y se apagan.','#151a1f',`
void frame(vec2 p){float R=1.108,w=.078,x;vec3 n=tor(R,w,x);vec2 v=rot(T*.03)*u*r;float o=fb3(vec3(v*2.2,T*.07)),q=fb3(vec3(v*2.6+o*1.2,5.-T*.06));vec3 fl=.5+.5*cos(TAU*(q*1.9+o*.7+T*.06+vec3(0,.33,.67)));fl=pow(fl,vec3(1.7));float on=ss(.40,.62,fb3(vec3(v*2.4-o*1.2,9.+T*.10)));vec3 c=mix(vec3(.24,.32,.38),mix(vec3(dot(fl,vec3(.33))),fl,.62)*vec3(.72,.82,.98),.12+.60*on);
 c*=.22+.70*sat(dot(n,normalize(vec3(-.4,.75,.65))));over(c+env(refl(n))*(.04+.35*pow(1.-n.z,3.)),ed(R,w));vidrio(R,w,.35);}`],
['seda','Seda','Un degradado cálido que fluye sin cortes. El más discreto.','#1b1218',`
void frame(vec2 p){float R=1.098,w=.058,x=(r-R)/w;float k=a+T*.55+.35*sin(a*2.-T*.4);vec3 c=mix(vec3(1.30,.13,.20),vec3(1.45,.48,.06),.5+.5*sin(k));c=mix(c,vec3(.52,.07,.95),ss(-.1,1.,sin(k+2.3)));c*=.92+.16*(1.-x*x);over(c*.95,ed(R,w));glow(c*.10*exp(-abs(r-R)*14.)*step(R+w,r));}`],
].map(([id,name,what,bg,src])=>({id,name,what,bg,src}));

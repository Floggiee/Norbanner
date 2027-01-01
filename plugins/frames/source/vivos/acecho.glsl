/* Alguien se asoma por detrás. K: 0 ángulo, 1 cuánto asoma, 2 ladea, 3 gira la cara, 4 máscara (0-2), 5 rumbo del cuchillo, 6-7 su puño, 8 edad de la grieta, 9-10 dónde, 11 cuchillo a la vista */
#define ZMAX .70
#define PASOS 48
#define FRENO .82
vec3 CC;mat2 RL,RG;vec2 DK;int MA;vec2 UR,TR;
void prepara(){float a=K[0];UR=vec2(sin(a),cos(a));TR=vec2(UR.y,-UR.x);float r=mix(.52,1.245,K[1]);CC=vec3(UR*r,-.20);RL=rot(-K[2]);RG=rot(K[3]);DK=vec2(cos(K[5]),sin(K[5]));MA=int(K[4]+.5);}
vec3 suyo(vec3 p){vec3 q=p-CC;q.xy=RL*q.xy;q.xz=RG*q.xz;return q/1.06;}
float gF,gH,gK,gP,gR,gG;vec3 gq;
float map(vec3 p){gR=length(vec2(length(p.xy)-1.04,p.z))-.032;gF=gH=gK=gP=gG=9.;vec3 q=suyo(p);gq=q;float b=length(q)-.52;
 if(b<.25){vec3 o=vec3(abs(q.x),q.yz);
  float d=elip(q-vec3(0,.02,.02),vec3(.265,.345,.27));d=smin(d,elip(q-vec3(0,-.20,.07),vec3(.165,.16,.18)),.10);
  if(MA==0){d=smin(d,cono(o,vec3(0,.07,.275),vec3(0,-.045,.325),.026,.040),.04);d=smin(d,elip(o-vec3(.11,.105,.235),vec3(.11,.030,.045)),.04);d=smin(d,elip(o-vec3(.125,-.06,.215),vec3(.07,.06,.05)),.05);d=smin(d,elip(q-vec3(0,-.150,.262),vec3(.070,.024,.030)),.02);}
  else if(MA==1){d=smin(d,cono(o,vec3(0,.10,.285),vec3(0,-.03,.305),.018,.026),.06);d=max(d,-(length(vec2(o.y-.015,o.x*0.))-.0)*0.-9.);}
  else{d+=.007*sin(q.y*26.+sin(q.x*13.)*1.6)*ss(.0,.2,q.z)*ss(.0,.16,abs(q.y-.03))+.006*sin(q.x*19.+2.*sin(q.y*11.))*sin(q.y*15.+1.);d=smin(d,elip(q-vec3(0,-.33,.02),vec3(.19,.07,.17)),.05);}
  vec3 e=o-vec3(.105,.045,.285);e.xy=rot(MA==0?.10:-.12)*e.xy;float oj=elip(e,vec3(.064,MA==0?.036:.046,.11));d=smax(d,-oj,.014);
  gF=d;
  /* pelo revuelto, o capucha del saco */
  if(MA==0){float me=.5+.5*sin(q.x*46.+q.y*9.+2.2*sin(q.y*9.+q.x*5.)+q.z*12.);gH=elip(q-vec3(0,.085,-.07),vec3(.285,.325,.285))-.016*me;gH=smin(gH,elip(o-vec3(.235,-.06,-.08),vec3(.065,.20,.15))-.02*me,.06);gH=smax(gH,q.z-.11-.16*ss(.20,.36,q.y)-.035*me,.03);}
  else if(MA==1){gH=max(abs(elip(q-vec3(0,.02,.0),vec3(.285,.36,.29)))-.006,min(abs(q.y-.10)-.018,abs(q.x)-.018));gH=max(gH,-.02-q.y);}
  gF*=1.06;gH*=1.06;}
 else gF=b;
 /* hombros oscuros, detrás de la foto */
 {vec3 s=p-vec3(CC.xy-UR*.0,-.34);s.xy=RL*s.xy;vec3 o=vec3(abs(s.x),s.yz);gP=smin(cono(s,vec3(0,-.20,.02),vec3(0,-.46,0),.13,.17),cono(o,vec3(.08,-.42,0),vec3(.33,-.53,-.02),.14,.14),.08);vec3 B=vec3(RL*(vec2(CC.x*.55,-.62)-CC.xy),-.06);gP=smin(gP,cono(s,vec3(.30,-.55,-.03),B,.16,.24),.06);gP=smin(gP,cono(s,vec3(-.30,-.55,-.03),B,.16,.24),.06);gP=min(gP,cono(o,vec3(.16,-.24,.10),vec3(.07,-.50,.17),.045,.03));}
 if(K[11]>.02){vec3 k=p-vec3(K[6],K[7],.20);vec2 u=vec2(dot(k.xy,DK),dot(k.xy,vec2(-DK.y,DK.x)));k=vec3(u,k.z);float L=.74;float x=k.x-.07;float lo=.062*sqrt(sat(1.-pow(sat(x/L),3.)));float bl=max(max(-x,x-L),max(k.y-.050,-k.y-lo));bl=max(bl,abs(k.z)-.004-.014*sat((k.y+lo)/.08));gK=bl*.85;
  float pu=max(abs(k.x+.10)-.17,length(k.yz*vec2(1.,1.3))-.045);gG=min(gG,pu);for(int i=CERO;i<4;i++){float f=float(i);gP=min(gP,cono(k,vec3(-.20+f*.062,.050,-.02),vec3(-.20+f*.062,-.030,.060),.036,.030));}gP=smin(gP,elip(k-vec3(-.12,.07,-.03),vec3(.15,.07,.07)),.03);gP=smin(gP,cono(k,vec3(-.14,.10,-.06),vec3(-.34,.42,-.34),.075,.10),.05);}
 return min(min(min(gF,gH),min(gK,gG)),min(gP,gR));}
Mat mat(vec3 p,inout vec3 n){float d=map(p);float u=n3(p*9.)*.6+n3(p*24.)*.4;
 if(gR<=d+.0005)return Mat(vec3(.20,.19,.20)*(.7+.5*u),1.,vec3(0),.9);
 if(gK<=d+.0005){float sa=ss(.50,.56,n3(vec3(p.xy*8.,2.)));vec3 c=mix(vec3(.88,.90,.94),vec3(.20,.004,.006),sa);return Mat(c,1.,vec3(.02)*(1.-sa),.9*(1.-sa));}
 if(gG<=d+.0005)return Mat(vec3(.10,.055,.03),.9,vec3(0),0.);if(gP<=d+.0005)return Mat(vec3(.030,.032,.040)*(.7+.6*u),.35,vec3(0),0.);
 vec3 q=gq,o=vec3(abs(q.x),q.yz);float fi=n3(q*70.);
 if(gH<gF){if(MA==0){float w=q.x*46.+q.y*9.+2.2*sin(q.y*9.+q.x*5.)+q.z*12.,me=.5+.3*sin(w)+.2*sin(w*2.7+1.);return Mat(vec3(.060,.036,.022)*(.35+me*1.1),.8,vec3(0),0.);}return Mat(vec3(.07,.045,.03),.6,vec3(0),0.);}
 vec3 e=o-vec3(.105,.045,.285);e.xy=rot(MA==0?.10:-.12)*e.xy;float oj=length(e.xy/vec2(.064,MA==0?.036:.046));float en=ss(1.12,.92,oj)*step(.05,q.z);vec3 c,em=vec3(0);
 float mu=n3(q*6.)*.6+n3(q*17.)*.4;
 if(MA==0){c=vec3(.84,.82,.77)*(.80+.28*mu);c*=mix(1.,.55,ss(1.9,1.0,oj));c*=mix(1.,.45,ss(.010,.0,abs(q.y+.150+.10*q.x*q.x))*ss(.075,.06,o.x)*step(0.,q.z));float g=abs(q.x-.105-.016*asin(sin(q.y*34.))-.02*sin(q.y*13.))-.001;c*=mix(1.,.25,ss(.006,.0,g)*ss(.02,.10,q.y)*.9);}
 else if(MA==1){c=vec3(.80,.74,.60)*(.66+.50*mu);/* agujeros en rombo y pintura gastada, a mi manera */
  vec2 g=vec2(q.x*13.,q.y*13.);g.x+=mod(floor(g.y),2.)*.5;vec2 f=fract(g)-.5;vec2 cn=(floor(g)+.5);float zo=step(.20,length(vec2(q.x,(q.y-.045)*1.7)-vec2(sign(q.x)*.105,0))+.085)*step(length(vec2(q.x*1.05,(q.y+.01)*.82)),.215);c=mix(c,vec3(.012),ss(.20,.14,length(f))*zo*step(0.,q.z));
  float pi=max(abs(q.x)-.030+.10*(q.y-.14),abs(q.y-.235)-.060);c=mix(c,vec3(.05,.16,.15),ss(.008,-.004,pi)*ss(.28,.5,u+.1));c=mix(c,vec3(.30,.12,.05),ss(.56,.72,u)*.7);c*=mix(1.,.5,ss(.008,.0,abs(length(vec2(q.x/.235,(q.y-.0)/.315))-1.)*.2));}
 else{float te=(sin(q.x*95.)*.5+.5)*(sin(q.y*95.)*.5+.5);c=vec3(.50,.38,.23)*(.60+.55*mu)*mix(1.,.72+.5*te,ss(.012,.004,PX));/* boca cosida */
  float bo=abs(q.y+.155-.35*q.x*q.x*1.6);float pu=abs(fract(q.x*24.)-.5)/24.;float on=ss(.155,.145,o.x)*step(0.,q.z);c=mix(c,vec3(.015),ss(.013,.005,bo)*on);c=mix(c,vec3(.02),ss(.0075,.003,pu)*ss(.044,.036,bo)*on);c=mix(c,vec3(.02),ss(.006,.001,abs(q.x-.03*sin(q.y*9.)))*step(.11,q.y)*ss(.3,.28,q.y)*.9);c=mix(c,vec3(.22,.015,.01),ss(.54,.70,n3(q*5.+3.))*.8);}
 c=mix(c,vec3(.004),en);float pup=length((o.xy-vec2(.105,.045)))-.0085;em=(MA==2?vec3(1.9,.12,.04):vec3(.75,.80,.85))*ss(.005,-.003,pup)*en*(MA==2?1.:.55);
 return Mat(c,MA==2?.1:.7,em,0.);}
vec4 luces(vec2 p,float z){vec3 c=vec3(0);float a=0.,r=length(p);
 /* niebla baja, fría */
 if(z<-5.){float h=humo(p*1.7+vec2(T*.14,0),T*.10);float ni=ss(.34,.82,h)*ss(1.66,1.0,r)*ss(1.3,-.9,p.y);ni*=r<1.?ss(.6,1.,r)*.35:1.;c+=vec3(.16,.20,.23)*ni;a=max(a,ni*.5);}
 /* la hoja rompe el cristal */
 if(K[8]<3.2&&r<1.&&z<.05){vec2 q=p-vec2(K[9],K[10]);float l=length(q),t=atan(q.y,q.x);float R=1.25*(1.-exp(-K[8]*16.));float k=9.;for(int i=CERO;i<9;i++){float f=float(i);float an=f/9.*TAU+(h1(f+2.)-.5)*.5;float da=mod(t-an+PI,TAU)-PI;float w=abs(sin(da)*l+quiebro(l*3.,f)*.10*l)/max(.3,1.);if(cos(da)>0.&&l<R*(.45+.55*h1(f+7.)))k=min(k,w);}for(int i=CERO;i<3;i++){float ra=.16+.22*float(i);float s=abs(l-ra*(1.+.16*quiebro(t*1.6,float(i)+30.)));if(l<R*.8&&h1(floor(t*1.43)+float(i)*9.)>.40)k=min(k,s);}
  float v=ss(3.2,2.0,K[8]);c+=vec3(.85,.95,1.05)*ss(.009+PX*.6,.001,k)*v*.9;a=max(a,ss(.016+PX,.002,k)*v*.55);c+=vec3(1.3)*halo(l,.05,.35)*exp(-K[8]*6.);}
 return vec4(c,a);}

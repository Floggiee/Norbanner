/* K: 0 ángulo de la cabeza (desde arriba, a la derecha), 1 onda, 2 boca, 3 fuego, 4 giro hacia ti, 5 parpadeo */
#define ZMAX .62
#define PASOS 64
#define FRENO .66
#define LARGO 5.25
vec3 HC,F,U;mat2 GY;vec3 P1[10];
vec2 eje(float b){float k=ss(.0,.55,b);return vec2(1.13+.115*sin(b*3.-K[1]*1.)*k+.05*(1.-k),.15*sin(b*2.-K[1]*.7+.8)*k+.16*(1.-k));}
vec3 lugar(float b){vec2 e=eje(b);float t=K[0]-b;return vec3(sin(t)*e.x,cos(t)*e.x,e.y);}
float ancho(float b){return mix(.098,.128,ss(.0,.9,b))*pow(sat(1.-b/LARGO),.55)+.010;}
const vec3 HA[5]=vec3[5](vec3(-.02,.07,.055),vec3(-.06,.03,.06),vec3(-.06,-.03,.07),vec3(-.04,-.07,.05),vec3(.30,.0,.05));
const vec3 HB[5]=vec3[5](vec3(-.20,.15,.10),vec3(-.22,.06,.13),vec3(-.20,-.06,.15),vec3(-.14,-.15,.10),vec3(.36,-.16,.20));
const vec3 HC2[5]=vec3[5](vec3(-.40,.36,.15),vec3(-.40,.05,.14),vec3(-.36,-.07,.18),vec3(-.27,-.17,.12),vec3(.06,-.24,.28));
const vec3 HS[5]=vec3[5](vec3(0,.030,.006),vec3(.015,.045,.004),vec3(.015,.042,.004),vec3(.012,.036,.004),vec3(.03,.012,.005));
void prepara(){float t=K[0]+.10;F=vec3(cos(t),-sin(t),0);U=vec3(sin(t),cos(t),0);HC=lugar(-.02)+F*.10+U*.055+vec3(0,0,.05);GY=rot(-K[4]);
 for(int i=0;i<2;i++){float b=i==0?1.0:3.0;vec3 c=lugar(b);c.z=max(c.z,.0);float a=K[0]-b;vec3 f=vec3(cos(a),-sin(a),0),u=vec3(sin(a),cos(a),0);float m=.05*sin(K[1]*2.+b);
  P1[i*5]=c+vec3(0,0,.05);P1[i*5+1]=c-u*.13-f*.13+vec3(0,0,.13);P1[i*5+2]=c-u*.26+f*(.02+m)+vec3(0,0,.09);P1[i*5+3]=f;P1[i*5+4]=u;}}
vec3 aCab(vec3 p){vec3 q=p-HC;q=vec3(dot(q,F),dot(q,U),q.z);q.xz=GY*q.xz;return q/1.18;}
float gB,gA,gH,gG,gL,gJ;vec3 gq;/* lomo, aleta, cabeza, cuernos y garras, patas, melena */
float map(vec3 p){float r=length(p.xy);float b=mod(K[0]-atan(p.x,p.y),TAU);if(b>TAU-.5)b-=TAU;
 float bb=clamp(b,-.02,LARGO);vec2 e=eje(bb);vec2 w=vec2(r-e.x,p.z-e.y);float an=ancho(bb);float fu=(b-bb)*r;
 float l=length(vec3(w,fu));gB=l-an;gq=vec3(b,w);
 float sie=fract(b*8.);float al=(an*.55+.045)*(1.-sie*.75)*ss(.25,.6,b);vec2 v=w;gA=max(max(abs(v.y)-.016*(1.3-sat((v.x-an)/al)),v.x-an-al),-v.x)+abs(fu);
 gL=9.;gG=9.;for(int i=CERO;i<2;i++){vec3 a=P1[i*5],c=P1[i*5+1],d=P1[i*5+2],f=P1[i*5+3],u=P1[i*5+4];if(length(p-c)>.5)continue;gL=min(gL,smin(cono(p,a,c,.075,.045),cono(p,c,d,.045,.030),.03));
   vec3 q=p-d;q=vec3(dot(q,f),dot(q,u),q.z);gL=smin(gL,length(q)-.045,.02);q.x=q.x;for(int j=CERO;j<3;j++){float s=float(j)-1.;{vec3 m=vec3(.085,-.03+s*.065,.045);gG=min(gG,min(cono(q,vec3(.02,-.01,0),m,.022,.018),cono(q,m,vec3(.10,-.11+s*.085,-.005),.018,.003)));}}
   }
 vec3 h=aCab(p);float lej=length(h-vec3(.08,.05,0))-.62;gH=lej;gJ=lej;if(lej<.25){vec3 o=vec3(h.xy,abs(h.z));
  float d=elip(h,vec3(.135,.098,.098));d=smin(d,cono(o,vec3(.08,.0,0),vec3(.30,-.005,0),.078,.050),.05);d=smin(d,elip(o-vec3(.315,.018,.022),vec3(.048,.040,.040)),.03);
  d=smin(d,cono(o,vec3(.15,.055,.055),vec3(-.02,.095,.082),.022,.032),.025);d=smin(d,elip(o-vec3(.0,-.035,.07),vec3(.09,.06,.05)),.03);
  float c=K[2]*.62;vec3 j=o-vec3(-.01,-.05,0);j.xy=rot(c)*j.xy;float m=cono(j,vec3(.02,-.012,0),vec3(.265,-.005,0),.052,.030);m=smin(m,cono(j,vec3(.20,-.02,0),vec3(.20,-.10,0),.022,.004),.02);
  gH=smin(d,m,.022);gH=smax(gH,-(length((o-vec3(.340,.030,.034)))-.014),.01);
  float t=9.;for(int i=CERO;i<3;i++){float f=float(i);t=min(t,cono(o,vec3(.30-f*.065,-.030,.030+f*.008),vec3(.305-f*.065,-.085+f*.014,.032+f*.008),.013,.002));}
  gG=min(gG,t*1.18);float s=sin(T*2.3+h.x*6.),me=9.,k=cono(o,vec3(-.19,.17,.095),vec3(-.17,.31,.13),.018,.004);
  for(int i=CERO;i<5;i++){vec3 g=vec3(0,1,0)*s;float v=bez(o,HA[i],HB[i]+g*HS[i].x,HC2[i]+g*HS[i].x*1.6,HS[i].y,HS[i].z);if(i==0)k=min(k,v);else me=min(me,v);}
  gG=min(gG,k*1.18);gJ=me*1.18;gH*=1.18;}
 return min(smin(smin(gB,gH,.05),gL,.03),min(min(gA*.8,gG),gJ));}
Mat mat(vec3 p,inout vec3 n){float d=map(p);vec3 h=aCab(p);float fino=ss(.045,.012,PX);
 if(gG<=d+.0006)return Mat(vec3(.98,.84,.55),1.4,vec3(.02),0.);
 if(gJ<=d+.0006)return Mat(mix(vec3(.95,.45,.06),vec3(1.1,.80,.30),sat(-h.x*2.)),.5,vec3(.10,.03,0),0.);
 if(gA*.8<=d+.0006)return Mat(vec3(1.0,.50,.07),.8,vec3(.12,.04,0),0.);
 vec3 ve=vec3(.008,.30,.16),ag=vec3(.02,.55,.36),or=vec3(.95,.66,.22);
 if(gH<gB){vec3 o=vec3(h.xy,abs(h.z));vec3 c=mix(ve,ag,ss(-.05,.1,h.y));c=mix(c,or,ss(-.055,-.085,h.y)*.8);
  float e=length((o-vec3(.095,.045,.070))/vec3(1.35,1.-.9*K[5],1.2))-.030;c*=ss(.0,.014,e)*.8+.2;vec3 em=vec3(0);if(e<0.){float pu=length(vec2((o.x-.098)*2.6,o.y-.045))-.014;em=vec3(2.4,1.0,.10)*ss(-.002,.005,pu);}
  float bo=ss(.02,-.01,abs(h.y+.045)-.012)*ss(-.02,.05,h.x)*K[2];c=mix(c,vec3(.25,.01,.01),bo);em+=vec3(1.6,.5,.06)*bo*K[3];return Mat(c,1.,em,0.);}
 float an=ancho(gq.x);float ps=atan(gq.z,-gq.y);/* 0 en la panza */
 vec4 e=escama(vec2(ps/TAU*14.,-gq.x*11.));float pz=ss(.95,.75,abs(ps));
 vec3 c=mix(ve,ag,e.z*.55+.35*ss(1.2,3.,abs(ps)));c*=mix(1.,mix(1.25,.30,ss(.5,1.,e.w)),fino*(1.-pz));
 float la=fract(gq.x*13.);c=mix(c,or*mix(1.,.45+.65*la,ss(.06,.02,PX)),pz);
 n=normalize(n+vec3(e.x,e.y,0)*.35*fino*(1.-pz));return Mat(c,1.1,vec3(0),0.);}
vec4 luces(vec2 p,float z){vec3 c=vec3(0);float a=0.;if(K[3]>.01){vec2 o=p-HC.xy;float cy=cos(K[4]);vec2 q=vec2(dot(o,F.xy),dot(o,U.xy));q=rot(.20)*q-vec2(.34*cy+.02,-.02);/* se curva con el aro */q.y+=q.x*q.x*.42;
  float L=1.05*K[3];float x=q.x/L;if(x>-.05&&x<1.05){float n=n3(vec3(q.x*6.-T*9.,q.y*7.,T*2.))*.6+n3(vec3(q.x*13.-T*15.,q.y*15.,T*3.+5.))*.4;float w=.030+.20*pow(sat(x),.8);float v=abs(q.y+(n-.5)*.16*x)/w;float k=ss(1.05,.15,v+x*.55*(.5+n))*ss(-.05,.03,x)*ss(1.,.55,x*(.65+.7*n));
   c=mix(vec3(1.3,.10,.0),vec3(2.6,1.25,.20),k)*k*1.15+vec3(1.6,1.3,.8)*pow(k,4.)*ss(.6,.0,x);a=k*.75;}}
 return vec4(c,a);}

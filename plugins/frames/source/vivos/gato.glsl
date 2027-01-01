/* K: 0 x, 1 y, 2 giro, 3 paso, 4 sentado, 5 aire, 6 mira (giro de cabeza), 7 cabeza arriba, 8 cola, 9 parpadeo, 10 agachado, 11 andando */
#define ZMAX .42
#define PASOS 46
#define FRENO .9
#define E 1.02
vec3 JC,JP,JN,JH,PF[4],RF[4],CF[4],TL[7];mat2 HY,HP;vec2 DE;float OR;
void prepara(){DE=vec2(cos(K[2]),sin(K[2]));float s=K[4],a=K[5],g=K[10],w=K[11],f=K[3];
 float bob=.010*sin(f*2.)*w;
 JP=mix(vec3(-.20,.325-g*.10+bob,0),vec3(-.13,.125,0),s);           /* cadera */
 JC=mix(vec3(.17,.335-g*.05-bob,0),vec3(.085,.315,0),s);            /* pecho */
 JP+=a*vec3(-.03,-.02,0);JC+=a*vec3(.04,.05,0);
 JN=JC+mix(vec3(.10,.085,0),vec3(.045,.13,0),s);JH=JN+mix(vec3(.055,.055,0),vec3(.035,.055,0),s)+vec3(0,K[7]*.02,0);
 for(int i=0;i<4;i++){float d=i<2?1.:-1.,z=(i%2==0)?.058:-.058;/* dos delante, dos detrás */
  float ph=f+(i%2==0?0.:PI)+(i<2?0.:1.25);float c=cos(ph),u=max(0.,sin(ph));
  vec3 h=(i<2?JC+vec3(.01,-.02,0):JP+vec3(-.01,-.01,0))+vec3(0,0,z);
  vec3 foot=vec3((i<2?.18:-.20)+c*.105*w,.024+u*.055*w,z*1.05);
  vec3 sf=i<2?vec3(.125,.024,z*.9):vec3(.045,.024,z*1.9);foot=mix(foot,sf,s);
  vec3 af=i<2?vec3(.46,.33+z*.5,z):vec3(-.50,.13+z*.5,z);foot=mix(foot,af,a);
  vec3 m=(h+foot)*.5;float L=length(h-foot);float q=i<2?-1.:1.;/* codo atrás, rodilla delante */
  m.x+=q*sqrt(max(0.,.0225+.0*L-L*L*.22))*.75*(1.-a);if(i>=2)m=mix(m,vec3(.03,.155,z*1.9),s);
  RF[i]=h;CF[i]=m;PF[i]=foot;}
 vec3 t=JP+vec3(-.085,.035,0);float an=mix(2.55,3.25,s)-a*.0+.25*a;TL[0]=t;for(int i=1;i<7;i++){float k=float(i)/6.;an+=mix(-.34+.42*sin(T*2.1+K[8]-k*2.6)*k,.50*(1.-k*.6)*-1.,s)*mix(1.,.3,a);
  float zz=s*.05*float(i);t+=vec3(cos(an),sin(an),0)*.078+vec3(0,0,mix(.012*sin(T*1.7-k*3.),.026,s));if(s>.5)t.y=max(t.y,.045);TL[i]=t;}
 HY=rot(K[6]);HP=rot(K[7]*.25);OR=.5+.5*sin(T*.9);}
/* De la barra a las medidas del gato; el cuerpo se curva con el aro. */
vec3 suyo(vec3 p){vec2 q=p.xy-vec2(K[0],K[1]);q=vec2(dot(q,DE),dot(q,vec2(-DE.y,DE.x)));q.y+=q.x*q.x/(2.*1.10)*(1.-K[5]);return vec3(q,p.z-.02)/E;}
vec3 aCabeza(vec3 q){q-=JH;q.xy=q.xy*HP;q.xz=HY*q.xz;return q;}
float cabeza(vec3 h){float d=elip(h,vec3(.108,.098,.100));d=smin(d,elip(h-vec3(.082,-.026,0),vec3(.052,.040,.050)),.045);d=smin(d,elip(h-vec3(.03,-.03,0),vec3(.085,.062,.098)),.03);
 vec3 o=vec3(h.xy,abs(h.z));float e=cono(o,vec3(-.012,.060,.052),vec3(-.020,.158,.078),.044,.006);e=max(e,-(cono(o,vec3(.040,.085,.062),vec3(.012,.150,.082),.026,.002)));return smin(d,e,.018);}
float cuerpo(vec3 q){float d=cono(q,JP,JC,.112,.108);d=smin(d,elip(q-JP-vec3(.0,-.005,0),vec3(.130,.128,.098)),.06);d=smin(d,cono(q,JC,JN,.100,.066),.07);return d;}
float patas(vec3 q){float d=9.;for(int i=CERO;i<4;i++){float a=cono(q,RF[i],CF[i],i<2?.050:.068,.036),b=cono(q,CF[i],PF[i],.036,.026);a=smin(a,b,.03);b=elip(q-PF[i]-vec3(.016,-.002,0),vec3(.040,.026,.030));d=min(d,smin(a,b,.02));}return d;}
float cola(vec3 q){float d=9.;for(int i=CERO;i<6;i++)d=min(d,cono(q,TL[i],TL[i+1],.034-.002*float(i),.032-.002*float(i)));return d;}
float aro(vec3 p){return length(max(abs(vec2(length(p.xy)-1.045,p.z))-vec2(.018,.04),0.))-.022;}
float gCu,gCo,gCa,gAr,gGa;
float gato(vec3 p){vec3 q=suyo(p);float b=length(q-vec3(0,.3,0))-.72;if(b>.25){gCu=gCo=gCa=b;return b*E;}
 gCu=smin(cuerpo(q),patas(q),.035);gCo=cola(q);gCa=cabeza(aCabeza(q));return smin(smin(gCu,gCo,.03),gCa,.035)*E;}
float map(vec3 p){gGa=gato(p);gAr=aro(p);return min(gGa,gAr);}
Mat mat(vec3 p,inout vec3 n){map(p);if(gAr<gGa)return Mat(vec3(1.25,.80,.36),1.,vec3(.16,.09,.03),1.);
 vec3 q=suyo(p),h=aCabeza(q);float ca=gCa,cu=gCu,co=gCo;
 vec3 na=vec3(.93,.36,.085),cr=vec3(.98,.88,.74),os=vec3(.50,.13,.025);vec3 c=na;float ru=n3(q*46.);
 if(ca<cu&&ca<co){c=mix(c,cr,ss(.0,.045,h.x-.040-max(0.,h.y+.01)*1.6)*ss(.02,-.01,h.y-.012));c=mix(c,cr,ss(-.03,-.06,h.y));
  float r=ss(.35,.75,sin(h.z*88.)*.5+.5)*ss(.018,.045,h.y)*ss(.10,.05,abs(h.z));c=mix(c,os,r*.75*ss(-.05,.02,h.x));
  c=mix(c,vec3(.95,.45,.42),ss(.012,.0,length(h-vec3(.132,-.012,0))-.012));
  vec3 o=vec3(h.xy,abs(h.z));float e=length((o-vec3(.083,.014,.045))/vec3(1.,mix(1.,.15,K[9]),1.))-.0235;
  vec3 oj=vec3(0);if(e<.0){float pu=length(vec2((o.z-.045)*2.2,o.y-.014))-.016;oj=mix(vec3(.02),vec3(.35,1.05,.35),ss(-.002,.004,pu));oj+=vec3(1.5)*ss(.007,.003,length(o-vec3(.10,.023,.052))-.003);return Mat(vec3(.02),.9,oj,0.);}
  c=mix(c,os*.35,ss(.007,.0,e)*.8);
  vec3 i=o-vec3(.040,.085,.062);if(h.y>.075&&h.x>.0)c=mix(c,vec3(.95,.52,.45),ss(.03,.0,abs(i.z-.008))*.7);
 }else if(co<cu){float k=length(q-JP);c=mix(c,os,ss(.45,.65,sin(k*52.)*.5+.5)*.8);c=mix(c,cr,ss(.05,.0,length(q-TL[6])-.03));}
 else{float l=dot(q-JP,normalize(JC-JP));float up=ss(-.03,.07,q.y-mix(JP.y,JC.y,sat(l*3.)));c=mix(c,os,ss(.50,.74,sin(l*50.+sin(q.y*30.)*.9)*.5+.5)*up*.78);
  c=mix(c,cr,ss(.02,-.06,q.y-mix(JP.y,JC.y,sat(l*3.)))*ss(.2,.26,q.y)*.8);c=mix(c,cr,ss(.075,.05,q.y));c=mix(c,cr,ss(.07,.02,length(q-JC-vec3(.09,-.0,0)))*.9);}
 n=normalize(n+(vec3(n3(q*70.),n3(q*70.+9.),n3(q*70.+19.))-.5)*.35*ss(.02,.006,PX));
 return Mat(c*(.86+.28*ru),.12,c*.05*pow(1.-sat(n.z),2.),0.);}
vec4 luces(vec2 p,float z){vec3 c=vec3(0);float r=length(p);
 float s=mod(atan(p.x,p.y)-T*.9,TAU)/TAU;float d=abs(r-1.045);c+=vec3(1.5,.85,.25)*pow(s,10.)*ss(1.,.975,s)*halo(d,.018,.13)*1.1*step(z,.12);
 /* polvo de oro que deja al andar y al saltar */
 for(int i=CERO;i<12;i++){float f=float(i),u=fract(T*.55+f*.0833);vec2 o=vec2(K[0],K[1])-DE*(.12+u*.75*(.4+K[5]))+vec2(-DE.y,DE.x)*(.10+.30*(h1(f+3.)-.3)+.25*u);float l=dot(p-o,p-o);c+=vec3(1.9,1.1,.35)*halo(sqrt(l),.012,.06)*1.2*(1.-u)*ss(0.,.1,u)*(.45*K[11]+1.1*K[5])*step(z,-5.);}
 return vec4(c,0);}

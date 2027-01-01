/* Dos sables de luz. K: 0-2 x,y,rumbo del azul; 3-5 del rojo; 6 choque; 7-8 dónde; 9-10 giro de cada uno; 11 largo */
#define ZMAX .5
#define PASOS 34
#define FRENO .95
vec2 D1,D2;void prepara(){D1=vec2(cos(K[2]),sin(K[2]));D2=vec2(cos(K[5]),sin(K[5]));}
float gR;vec3 gq;int gM;
/* Empuñadura propia: cuerpo estriado, collar, botón y una guarda en anillo. */
float puno(vec3 q,float t){float l=length(q.yz);float d=max(l-.040-.006*ss(-.2,.2,sin(q.x*120.))*step(q.x,-.13),abs(q.x+.17)-.17);d=min(d,max(l-.056,abs(q.x+.015)-.022));d=min(d,max(l-.050,abs(q.x+.345)-.022));
 d=min(d,max(length(vec2(q.x+.10,q.y))-.020,abs(q.z-.035)-.02));if(t>.5)d=min(d,length(vec2(length(q.xy-vec2(-.015,0))-.0,q.z))*0.+max(abs(q.x+.015)-.012,abs(abs(q.y)-.085)-.030+max(0.,abs(q.z)-.02)));return d;}
float map(vec3 p){vec2 o=p.xy-vec2(K[0],K[1]);vec3 a=vec3(dot(o,D1),dot(o,vec2(-D1.y,D1.x)),p.z-.17);o=p.xy-vec2(K[3],K[4]);vec3 b=vec3(dot(o,D2),dot(o,vec2(-D2.y,D2.x)),p.z-.26);
 float u=puno(a/1.15,0.)*1.15,v=puno(b/1.15,1.)*1.15;gR=length(vec2(length(p.xy)-1.045,p.z))-.030;float d=min(min(u,v),gR);gM=d==gR?0:d==u?1:2;gq=(gM==1?a:b)/1.15;return d;}
vec3 AZ=vec3(.10,.45,2.2),RO=vec3(2.3,.07,.05);
Mat mat(vec3 p,inout vec3 n){map(p);vec2 q=p.xy;/* el metal recoge la luz de las hojas */
 vec2 e1=q-vec2(K[0],K[1]),e2=q-vec2(K[3],K[4]);float a=length(e1-D1*clamp(dot(e1,D1),0.,K[11])),b=length(e2-D2*clamp(dot(e2,D2),0.,K[11]));vec3 l=AZ*.05/(a*a+.05)+RO*.05/(b*b+.05);
 if(gM==0)return Mat(vec3(.34,.35,.40),1.,l*.38*(.4+.6*sat(n.z)),1.);
 vec3 c=vec3(.72,.74,.78);if(gq.x<-.13)c=vec3(.10,.10,.12);if(abs(gq.x+.015)<.024||abs(gq.x+.345)<.024)c=gM==1?vec3(.85,.87,.9):vec3(.75,.50,.22);
 vec3 e=l*.10;if(length(vec2(gq.x+.10,gq.y))<.018&&gq.z>.04)e+=(gM==1?AZ:RO)*.8;return Mat(c,1.,e,.9);}
vec3 hoja(vec2 p,vec2 o,vec2 d,vec3 c,float w){vec2 q=p-o;float x=dot(q,d),y=dot(q,vec2(-d.y,d.x)),L=K[11];float t=clamp(x,.02,L);float l=length(vec2(x-t,y));float fl=1.+.06*sin(T*57.)+.05*sin(T*91.+x*9.);
 vec3 s=c*(halo(l,.020,.34)*.85+halo(l,.05,.14)*.5)*fl;s+=vec3(3.2)*ss(.030+PX,.012,l)*step(-.01,x);
 /* estela del giro */
 float r=length(q),an=atan(y,x);float g=-w*.085;if(abs(g)>.03&&r<L+.02&&r>.1){float k=an/g;if(k>0.&&k<1.)s+=c*(1.-k)*(1.-k)*.75*ss(.1,L*.7,r)*ss(L+.02,L-.04,r);}return s;}
vec4 luces(vec2 p,float z){vec3 c=vec3(0);float r=length(p);float h1_=step(z,.24);
 c+=hoja(p,vec2(K[0],K[1]),D1,AZ,K[9])*step(z,.30)+hoja(p,vec2(K[3],K[4]),D2,RO,K[10]);
 if(K[6]>.01){vec2 q=p-vec2(K[7],K[8]);float l=length(q),f=K[6];c+=vec3(2.4,2.2,2.6)*halo(l,.07*f,.62)*f*1.3;c+=vec3(1.6,1.5,2.)*f*f*halo(abs(q.y),.008,.10)*pow(ss(.80,.0,abs(q.x)),2.)*.9;
  float u=1.-f;for(int i=CERO;i<16;i++){float k=float(i);float a=h1(k+floor(K[7]*40.))*TAU;vec2 v=vec2(cos(a),sin(a)+.3)*(.5+1.1*h1(k+5.));vec2 o=v*u*1.1-vec2(0,1.3*u*u);vec2 d=normalize(v-vec2(0,2.4*u));vec2 w=q-o;float y=abs(dot(w,vec2(-d.y,d.x))),x=abs(dot(w,d));c+=vec3(2.6,1.7,.8)*halo(y,.006,.03)*ss(.08,.0,x)*1.2*f;}}
 float a=max(c.r,max(c.g,c.b));return vec4(c,a*.6);}

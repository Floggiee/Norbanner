/* K: 0 aparta, 1 aprieta, 2-3 mira, 4 parpadeo, 5 respira */
#define ZMAX .55
#define PASOS 54
#define FRENO .78
vec3 A1[8],B1[8],C1[8],B2[8],C2[8];
void prepara(){for(int i=0;i<8;i++){float s=i<4?1.:-1.;int j=i<4?i:i-4;float k=float(j);float t=s*(.62+k*.70+.0*k);float w=T*(.9+.13*k)+k*1.9+(s<0.?2.2:0.);float ap=K[0],ag=K[1];
  float o=.13*sin(w),o2=.16*sin(w*1.3+1.);vec2 u=vec2(sin(t),cos(t)),v=vec2(sin(t+s*.10+o*.6),cos(t+s*.10+o*.6));float q=t+s*(.34+o)*(1.-ag*.4),q2=t+s*(.70+o2)*(1.-ag*.9);
  A1[i]=vec3(u*.90,-.20);B1[i]=vec3(v*mix(1.52,1.40,ag),-.10);C1[i]=vec3(vec2(sin(q),cos(q))*mix(mix(1.03,1.16,ap),.90,ag),.10);
  vec3 tg=C1[i]-B1[i];float ri=mix(mix(.74,1.12,ap),.42,ag);B2[i]=C1[i]+tg*.55+vec3(0,0,.03);C2[i]=vec3(vec2(sin(q2),cos(q2))*ri*(1.+.08*sin(w*1.7)),.08+.03*sin(w));}}
/* Los tentáculos que este rayo puede tocar, mirados desde delante: los demás ni se miden. */
#define ANTES mira
int QUE;vec2 DONDE;
float tira(vec2 p,vec2 a,vec2 b){vec2 e=b-a,q=p-a;return length(q-e*sat(dot(q,e)/dot(e,e)));}
float tramo(vec2 p,vec2 a,vec2 b,vec2 c){vec2 m=(a+2.*b+c)*.25;return min(tira(p,a,m),tira(p,m,c))-length(a-2.*b+c)*.0625;}
void mira(vec2 p){QUE=0;DONDE=p;for(int i=CERO;i<8;i++){float d=min(tramo(p,A1[i].xy,B1[i].xy,C1[i].xy)-.125,tramo(p,C1[i].xy,B2[i].xy,C2[i].xy)-.088);if(d<.07)QUE+=1<<i;}}
float gT,gH,gO,gR,gh;float gs;
float cabezaP(vec3 p){float re=.02*K[5];vec3 o=vec3(abs(p.x),p.yz);float d=elip(p-vec3(K[2]*.03,1.40+re*.5,-.06),vec3(.345-re,.345+re,.30));d=smin(d,elip(p-vec3(0,1.10,-.04),vec3(.30,.20,.22)),.12);d=smin(d,length(o-vec3(.205+K[2]*.02*sign(p.x),1.215,.145))-.105,.05);return d;}
float ojoP(vec3 p){return length(vec3(abs(p.x),p.yz)-vec3(.205+K[2]*.02*sign(p.x),1.215,.172))-.092;}
float map(vec3 p){gT=9.;gh=0.;bool solo=p.x==DONDE.x&&p.y==DONDE.y;for(int i=CERO;i<8;i++){if(solo?((QUE>>i)&1)==0:dot(p.xy,B1[i].xy)<-.1)continue;float h,g;float a=bezH(p,A1[i],B1[i],C1[i],.125,.088,h),b=bezH(p,C1[i],B2[i],C2[i],.088,.020,g);float d=smin(a,b,.02);if(d<gT){gT=d;gh=a<b?h*.5:.5+g*.5;gs=float(i);}}
 gH=cabezaP(p);gO=ojoP(p);gR=length(vec2(length(p.xy)-1.03,p.z))-.032;return min(min(smin(gT,gH,.06),gO),gR);}
Mat mat(vec3 p,inout vec3 n){float d=map(p);if(gR<=d+.0005)return Mat(vec3(.62,.58,.78),1.,vec3(0),1.);
 if(gO<=d+.0005&&gO<gH+.02){vec3 o=p;float s=sign(p.x);vec2 q=p.xy-vec2(s*.205+K[2]*.02,1.215)-vec2(K[2],K[3])*.034;float l=length(q*vec2(.62,1.55+6.*K[4]))-.0;vec3 c=mix(vec3(1.5,.95,.16),vec3(.75,.28,.02),ss(.0,.085,length(q)));vec3 em=c*.75*ss(.034,.040,l)*(1.-K[4]);float pa=ss(.050,.062,(p.y-1.215)+K[4]*.16);if(pa>.5)return Mat(vec3(.20,.03,.22),.9,vec3(0),0.);return Mat(vec3(.02),1.8,em,0.);}
 vec3 a=vec3(.30,.030,.34),b=vec3(.62,.07,.40),z=vec3(.95,.45,.52);float m=n3(p*9.),m2=n3(p*26.);vec3 c=mix(a,b,ss(.3,.7,m));c*=.8+.4*m2;vec3 em=vec3(0);
 if(gT<gH){float r=length(p.xy);/* ventosas por el lado de la foto */float s=gh*26.;float la=sat(dot(normalize(n.xy+1e-4),-normalize(p.xy)))*(gh>.42?1.:.3);float v=length(vec2(fract(s)-.5,(la-.72)*1.6));c=mix(c,z,ss(.35,.8,la)*.65);c=mix(c,z*1.15,ss(.34,.26,v)*ss(.5,.6,la));c*=mix(1.,.45,ss(.10,.05,v)*ss(.5,.6,la));em=vec3(.02,.55,.75)*ss(.16,.08,length(vec2(fract(gh*9.+gs*.37)-.5,n.z-.93)))*.35*(.6+.4*sin(T*2.-gh*14.+gs));}
 else{float l=length(vec2(abs(p.x)-.13-.05*sin(floor(p.y*9.)*3.),fract(p.y*9.)-.5)*vec2(9.,1.));em=vec3(.02,.55,.75)*ss(.30,.18,l)*ss(1.38,1.45,p.y)*.30*(.6+.4*sin(T*2.+p.y*9.));}
 return Mat(c,1.3,em,0.);}
vec4 luces(vec2 p,float z){vec3 c=vec3(0);if(z>-5.)return vec4(0);/* burbujas con luz */
 for(int i=CERO;i<12;i++){float f=float(i),u=fract(T*(.16+.10*h1(f))+h1(f+4.));vec2 o=vec2((h1(f+8.+floor(T*(.16+.10*h1(f))+h1(f+4.)))-.5)*2.7+.07*sin(u*14.+f),-1.55+u*3.1);float R=.018+.030*h1(f+2.);float l=length(p-o);float k=ss(.014+PX*.5,.0,abs(l-R))*.55+ss(.014,.0,length(p-o-vec2(-R*.35,R*.35)))*.9;c+=vec3(.25,.95,1.25)*k*ss(0.,.1,u)*ss(1.,.85,u)*.7;}
 return vec4(c,0);}

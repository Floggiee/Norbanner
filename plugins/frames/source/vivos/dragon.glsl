/* Dragón mecánico, de frente: placas de acero facetadas; dos compuertas dentadas tapan o dejan ver la foto.
   K: 0 abertura, 1 mira x, 2 mira y, 3 rabia, 4 parpadeo, 5 vapor */
#define PROPIO
/* Puntos de cada placa (lado derecho; el otro es su espejo). */
const vec2 V[72]=vec2[72](
 vec2(0,1.70),vec2(.11,1.46),vec2(.20,1.16),vec2(.15,.93),vec2(.07,.80),vec2(0,.77),
 vec2(.15,1.27),vec2(.24,1.45),vec2(.60,1.36),vec2(.99,1.04),vec2(.60,1.13),vec2(.24,1.05),
 vec2(.20,.90),vec2(.30,.94),vec2(.66,1.00),vec2(1.02,.84),vec2(.93,.56),vec2(.60,.80),
 vec2(.34,1.44),vec2(.72,1.53),vec2(1.14,1.49),vec2(1.46,1.74),vec2(1.34,1.25),vec2(.80,1.22),
 vec2(1.07,.46),vec2(1.20,.74),vec2(1.56,1.10),vec2(1.47,.66),vec2(1.32,.40),vec2(1.14,.20),
 vec2(1.14,.12),vec2(1.30,.28),vec2(1.68,.50),vec2(1.52,.10),vec2(1.34,-.10),vec2(1.14,-.16),
 vec2(0,-.84),vec2(.10,-.90),vec2(.24,-1.05),vec2(.28,-1.25),vec2(.13,-1.44),vec2(0,-1.62),
 vec2(.27,-.96),vec2(.66,-.84),vec2(.98,-.50),vec2(1.16,-.58),vec2(.84,-1.06),vec2(.32,-1.28),
 vec2(1.13,-.26),vec2(1.30,-.18),vec2(1.64,-.06),vec2(1.48,-.40),vec2(1.28,-.62),vec2(1.08,-.56),
 vec2(.42,-1.22),vec2(.84,-1.02),vec2(1.10,-.84),vec2(1.46,-.78),vec2(1.10,-1.16),vec2(.62,-1.38),
 vec2(.045,1.28),vec2(.09,1.20),vec2(.10,1.02),vec2(.06,.93),vec2(.03,.95),vec2(.03,1.24),
 vec2(.30,1.47),vec2(.42,1.60),vec2(.60,1.66),vec2(.52,1.54),vec2(.44,1.48),vec2(.36,1.44));
float AB,TY,BY,VA;vec2 OJ;
void prepara(){AB=K[0];TY=mix(-.50,0.,AB);BY=mix(.36,0.,AB);OJ=vec2(K[1],K[2]);VA=.05*sin(T*1.3)+.16*K[3]-.06;}
float gD,gS,gB;int gM;vec3 gq;vec2 gG;
float dente(float x){return (abs(fract(x*3.2)-.5)*2.-.5)*.20;}
/* Todo son placas vistas de frente: la altura de la más alta en este punto, sin buscarla a pasos.
   gS dice a qué distancia está la más cercana, para la sombra. */
float gZ;void pon(float d,float h,float b,int m,vec2 g,vec2 q){gS=min(gS,d);if(d<0.){float z=h+min(-d,b);if(z>gZ){gZ=z;gM=m;gD=d;gG=-d<b?g:vec2(0);gq=vec3(q,z);}}}
float alto(vec2 p){vec2 a=vec2(abs(p.x),p.y);float sx=p.x<0.?-1.:1.,r=length(p);gZ=-9.;gS=9.;gM=0;
 for(int k=CERO;k<11;k++){int gr=k<4||k==10?1:(k==6||k==7||k==9?2:0);vec2 q=a-vec2(0,gr==1?TY:gr==2?BY:0.);float gi=0.;
  if(k==4||k==5||k==8){vec2 c=k==4?vec2(1.10,.32):k==5?vec2(1.13,-.06):vec2(1.08,-.42);gi=k==8?VA:-VA;q=rot(gi)*(q-c)+c;}
  if(k==3){vec2 c=vec2(.36,1.40);gi=-VA*.35;q=rot(gi)*(q-c)+c;}
  float h=k==0?.40:k==1?.33:k==2?.25:k==3?.26:k==6?.34:k==7?.27:k==10?.43:.17;float b=k==10?.02:k==2||k==7?.060:.125;
  int o=k*6;vec2 v0=V[o];float d=99.,s=1.;vec2 vj=V[o+5],ce=vec2(0);for(int i=CERO;i<6;i++){vec2 vi=V[o+i],e=vj-vi,w=q-vi,c=w-e*sat(dot(w,e)/dot(e,e));float l=dot(c,c);/* en las placas del centro, la línea de espejo no es un borde */if(!((k==0||k==6)&&abs(vi.x)+abs(vj.x)<.001)&&l<d){d=l;ce=c;}bvec3 t=bvec3(q.y>=vi.y,q.y<vj.y,e.x*w.y>e.y*w.x);if(all(t)||all(not(t)))s=-s;vj=vi;}
  d=s*sqrt(d);vec2 g=rot(-gi)*(ce/max(length(ce),1e-5)*s);g.x*=sx;pon(d+.006,h,b,k+1,g,q);}
 float an=atan(p.x,p.y)/TAU*28.,fa=fract(an)-.5;float se=abs(fa)*TAU/28.*r-.112,ra=abs(r-1.105)-.085;vec2 u=p/max(r,1e-4);pon(max(ra,se),.10,.022,20,ra>se?u*sign(r-1.105):vec2(u.y,-u.x)*sign(fa),p);
 float y=(r-1.012)/.016;if(abs(y)<1.)pon(-.001,.06+.016*sqrt(1.-y*y),0.,21,u*0.,p);
 vec2 m=vec2(.62+TY,-.56+BY);float md=mix(m.x,m.y,.52),x=a.x-1.045;if(p.y<m.x&&p.y>m.y){bool ca=p.y<md;float R=ca?.046:.026;gS=min(gS,abs(x)-R);if(abs(x)<R){float z=.13+sqrt(R*R-x*x);if(z>gZ){gZ=z;gM=ca?23:22;gD=p.y-md;gG=vec2(x/max(z-.13,.004)*sx,0);}}}
 {float h=.90*AB+.004,l=-.90*AB-.004,c=dente(p.x),cu=(1.-a.x*a.x)*.06*AB,dp=(fract(p.x*3.2)<.5?-1.:1.)*.75;
  float d=-(p.y-h-c*mix(1.,.9,AB)-cu)*.66;pon(max(d,r-1.),.155,.040,24,d>r-1.?vec2(dp,-.66):u,p);
  d=(p.y-l-c*mix(1.,-.9,step(.02,AB)*AB)+cu)*.66;pon(max(d,r-1.),.145,.040,25,d>r-1.?vec2(-dp*mix(1.,-1.,step(.02,AB)*AB),.66):u,p);}
 return gZ;}
Mat mat(vec3 p,inout vec3 n){vec3 ac=vec3(.50,.54,.62),gr=vec3(.15,.165,.20),co=vec3(1.05,.46,.17);vec3 lz=vec3(2.6,.70,.06);float r=length(p.xy);float fino=ss(.045,.012,PX);
 float ce=n3(vec3(p.xy*vec2(4.,60.),1.))*.5+n3(vec3(p.xy*vec2(60.,4.),3.))*.5;ce=mix(.5,ce,ss(.012,.004,PX));float ra=.5+K[3]*.9;
 if(gM==21)return Mat(vec3(.02),.5,lz*(.55+.45*sin(atan(p.y,p.x)*2.-T*2.4))*ra*1.1,0.);
 if(gM==20){vec3 c=mix(gr,ac*.7,.4)*(.8+.4*ce);float an=fract(atan(p.x,p.y)/TAU*28.)-.5;float pe=length(vec2(an*TAU/28.*1.1,r-1.11))-.020;c=mix(c,gr*.3,ss(.006,.0,abs(pe))*fino);return Mat(c,1.,vec3(0),1.);}
 if(gM==22)return Mat(vec3(.95,.96,1.),1.,vec3(.03),1.);if(gM==23)return Mat(co*.8,1.,vec3(0),1.);
 if(gM>=24){float s=gM==24?1.:-1.;vec3 c=mix(gr,ac,.28)*(.75+.5*ce);float f=-gD;float li=min(abs(f-.13),abs(f-.30));c*=mix(1.,.25,ss(.014,.006,li)*fino);vec3 e=lz*ss(.022,.006,abs(f-.215))*ss(.72,.45,abs(p.x))*(.35+.5*K[3]);c=mix(c,vec3(1.,.97,.92),ss(.045,.02,f)*step(r,.985)*.8);return Mat(c,1.,e,1.);}
 int k=gM-1;vec2 q=gq.xy;vec3 c=k==10?co:(k==3||k==4||k==5||k==8||k==9)?mix(ac,gr,.35):ac;if(k==2||k==7)c=mix(gr,ac,.35);c*=.82+.36*ce;
 if(k==3||k==4||k==5||k==8||k==9){float pu=k==3?ss(1.25,.75,q.y)*ss(1.2,1.45,q.x):0.;c=mix(c,co,max(pu,ss(.035,.02,-gD)*.75));}
 c=mix(c,c*1.9+.08,ss(.016,.006,-gD)*.55);
 if(k<=2||k==6||k==7)c*=mix(1.,.35,ss(.010,.004,abs(-gD-.045))*fino*.7);
 vec3 e=vec3(0);
 /* ojos: una rendija en la sombra de la ceja */
 if(k==2||k==1||k==0){vec2 w=rot(.20)*(q-vec2(.40,.995)-vec2(OJ.x*sign(p.x)*.012,OJ.y*.006));float oj=max(abs(w.y)-mix(.034,.046,K[3])*(1.-.95*K[4])*(1.-abs(w.x)/.21),abs(w.x)-.19);
  if(k!=0){c=mix(c,vec3(.01),ss(.030,.015,oj));e=mix(vec3(3.2,.9,.07),vec3(3.2,2.3,1.1),ss(.0,-.022,oj))*ss(.004,-.004,oj)*mix(1.,1.6,K[3]);}}
 if(k==0){float na=length((q-vec2(.085,.865))*vec2(1.,.6))-.018;c=mix(c,vec3(.01),ss(.006,-.002,na));e+=lz*ss(.004,-.006,na)*(.2+K[3]*.8);}
 if(k==6){e+=lz*ss(.010,.004,abs(q.x-.085))*ss(-.95,-1.,q.y)*ss(-1.30,-1.25,q.y)*ra*.7;}
 return Mat(c,1.,e,.92);}
vec4 luces(vec2 p,float z){vec3 c=vec3(0);float a=0.,r=length(p);vec3 lz=vec3(1.6,.42,.04);
 if(z<-5.&&r<1.)c+=lz*pow(ss(.84,1.,r),2.)*.28*(.6+.9*K[3]);
 vec2 o=vec2(abs(p.x)-.40,p.y-TY-.995);c+=lz*max(0.,.0035/(dot(o*vec2(.55,1.),o*vec2(.55,1.))+.006)-.06)*.34*(.5+K[3])*(1.-K[4]);
 if(K[3]>.45||K[5]>.01){float f=max(K[5],ss(.45,1.,K[3])*.55)*ss(.05,.5,AB);for(int i=CERO;i<3;i++){float s=float(i)-1.;float k=floor(T*7.+s);vec2 u=vec2(s*.42+.1*(h1(k)-.5),.80*AB+.10+TY*.3),w=vec2(s*.36+.2*(h1(k+4.)-.5),-.80*AB-.08+BY*.3);float g=chispazo(p,u,w,s*7.+20.,.30)*step(z,.1);c+=(vec3(1.9,.62,.10)*g+vec3(1.4,1.1,.7)*g*g*.3)*f*1.2;}}
 if(K[5]>.01){float u=1.-K[5];for(int i=CERO;i<8;i++){float f=float(i);float s=mod(f,2.)*2.-1.;vec2 o=vec2(s*(.98+u*(.25+.35*h1(f))),(h1(f+3.)-.5)*.9+u*.35*h1(f+5.));float l=length(p-o);float R=.06+.16*u;float k=ss(R,.0,l)*(1.-u)*.35*ss(0.,.08,u);c+=vec3(.55,.58,.62)*k;a+=k;}
  for(int i=CERO;i<10;i++){float f=float(i);vec2 v=vec2(h1(f+11.)-.5,.2+h1(f+13.)*.8)*2.2;vec2 o=vec2((h1(f+17.)-.5)*1.4,0.)+v*u-vec2(0,2.2*u*u);float l=dot(p-o,p-o);c+=vec3(2.6,1.0,.2)*halo(sqrt(l),.012,.07)*1.1*ss(1.,.3,u)*ss(.0,.03,u);}}
 return vec4(c,a);}
vec4 rayo(vec2 p){float z=alto(p),r=length(p);vec3 C=vec3(0);float A=0.;
 if(z>-5.){vec3 n=normalize(vec3(gG*(gM>=24?.9:1.),1.));if(gM==22||gM==23)n=normalize(vec3(gG,1.));Mat m=mat(vec3(p,z),n);
  float som=1.,ao=1.;for(int i=CERO;i<3;i++){float s=i==0?.05:i==1?.12:.24;float h=alto(p+SOL.xy*s)-(z+SOL.z*s*.75);som=min(som,1.-.85*ss(-.03,.05,h));if(h>-5.)ao=min(ao,1.-.45*ss(.0,.20,h+SOL.z*s*.75));}
  C=luzDe(m,n,ao,som);A=1.;}
 else if(r<1.){alto(p+vec2(-.05,.08));A=.55*ss(.16,-.02,gS);}
 vec4 g=luces(p,z>-5.?z:-9.);return vec4(C+g.rgb,max(A,sat(g.a)));}

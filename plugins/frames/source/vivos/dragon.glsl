/* Dragón mecánico, de frente: cabeza estrecha y placas finas pegadas al aro; dos compuertas dentadas tapan la foto.
   K: 0 abertura, 1 mira x, 2 mira y, 3 rabia, 4 parpadeo, 5 vapor */
#define NPL 11
const vec2 V[66]=vec2[66](
 vec2(0,1.66),vec2(.07,1.46),vec2(.130,1.20),vec2(.10,1.02),vec2(.045,.88),vec2(0,.84),
 vec2(.11,1.25),vec2(.17,1.40),vec2(.42,1.38),vec2(.76,1.13),vec2(.46,1.18),vec2(.17,1.10),
 vec2(.13,.97),vec2(.22,1.01),vec2(.46,1.07),vec2(.80,.93),vec2(.84,.74),vec2(.46,.95),
 vec2(.22,1.41),vec2(.38,1.50),vec2(.62,1.60),vec2(.90,1.79),vec2(.80,1.50),vec2(.50,1.32),
 vec2(1.09,.42),vec2(1.14,.64),vec2(1.23,1.02),vec2(1.29,.68),vec2(1.25,.40),vec2(1.15,.24),
 vec2(1.145,.16),vec2(1.22,.36),vec2(1.38,.66),vec2(1.39,.30),vec2(1.29,.04),vec2(1.15,-.10),
 vec2(0,-.90),vec2(.065,-.95),vec2(.14,-1.06),vec2(.155,-1.20),vec2(.07,-1.36),vec2(0,-1.54),
 vec2(.16,-1.01),vec2(.60,-.85),vec2(.97,-.46),vec2(1.07,-.49),vec2(.74,-.96),vec2(.20,-1.19),
 vec2(1.14,-.20),vec2(1.24,-.02),vec2(1.42,.20),vec2(1.38,-.14),vec2(1.24,-.42),vec2(1.10,-.48),
 vec2(.78,-.97),vec2(.96,-.78),vec2(1.10,-.58),vec2(1.34,-.32),vec2(1.22,-.72),vec2(.96,-1.02),
 vec2(.026,1.34),vec2(.050,1.24),vec2(.056,1.08),vec2(.034,1.00),vec2(.016,1.02),vec2(.016,1.30));
const float PH[11]=float[11](.38,.32,.25,.26,.16,.17,.33,.26,.16,.15,.41);const float PB[11]=float[11](.09,.07,.05,.07,.07,.07,.09,.05,.07,.07,.015);
const int PG[11]=int[11](1,1,1,1,0,0,2,2,0,2,1);const vec3 PV[11]=vec3[11](vec3(0),vec3(0),vec3(0),vec3(.3,1.4,-.5),vec3(1.12,.3,-1),vec3(1.15,0,-1.2),vec3(0),vec3(0),vec3(1.12,-.35,-1.2),vec3(.85,-.95,-1),vec3(0));
//PLACAS
void prepara(){AB=K[0];TY=mix(-.46,0.,AB);BY=mix(.36,0.,AB);OJ=vec2(K[1],K[2]);VA=.06*sin(T*1.3)+.22*K[3]-.06;}
float alto(vec2 p){placas(p);aroSeg(p,1.078,.050,32.,.10);carril(p);piston(p,1.03,.58+TY,-.52+BY);compuertas(p,3.2,.20,.90);return gZ;}
Mat mat(vec3 p,inout vec3 n){vec3 ac=vec3(.50,.54,.62),gr=vec3(.15,.165,.20),co=vec3(1.05,.46,.17);vec3 lz=vec3(2.6,.70,.06);float r=length(p.xy);float fino=ss(.045,.012,PX);
 float ce=cepillado(p.xy);float ra=.5+K[3]*.9;
 if(gM==21)return Mat(vec3(.02),.5,lz*(.55+.45*sin(atan(p.y,p.x)*2.-T*2.4))*ra*1.1,0.);
 if(gM==20){vec3 c=mix(gr,ac*.7,.4)*(.8+.4*ce);float an=fract(atan(p.x,p.y)/TAU*32.)-.5;float pe=length(vec2(an*TAU/32.*1.08,r-1.078))-.014;c=mix(c,gr*.3,ss(.006,.0,abs(pe))*fino);return Mat(c,1.,vec3(0),1.);}
 if(gM==22)return Mat(vec3(.95,.96,1.),1.,vec3(.03),1.);if(gM==23)return Mat(co*.8,1.,vec3(0),1.);
 if(gM>=24){float s=gM==24?1.:-1.;vec3 c=mix(gr,ac,.28)*(.75+.5*ce);float f=-gD;float li=min(abs(f-.13),abs(f-.30));c*=mix(1.,.25,ss(.014,.006,li)*fino);vec3 e=lz*ss(.022,.006,abs(f-.215))*ss(.72,.45,abs(p.x))*(.35+.5*K[3]);c=mix(c,vec3(1.,.97,.92),ss(.045,.02,f)*step(r,.985)*.8);return Mat(c,1.,e,1.);}
 int k=gM-1;vec2 q=gq.xy;vec3 c=k==10?co:(k==3||k==4||k==5||k==8||k==9)?mix(ac,gr,.35):ac;if(k==2||k==7)c=mix(gr,ac,.35);c*=.82+.36*ce;
 if(k==3||k==4||k==5||k==8||k==9){float pu=k==3?ss(1.56,1.74,q.y):0.;c=mix(c,co,max(pu,ss(.035,.02,-gD)*.75));}
 c=mix(c,c*1.9+.08,ss(.016,.006,-gD)*.55);
 if(k<=2||k==6||k==7)c*=mix(1.,.35,ss(.010,.004,abs(-gD-.045))*fino*.7);
 vec3 e=vec3(0);
 /* ojos: una rendija en la sombra de la ceja */
 if(k==2||k==1||k==0){vec2 w=rot(.20)*(q-vec2(.285,1.060)-vec2(OJ.x*sign(p.x)*.012,OJ.y*.006));float oj=max(abs(w.y)-mix(.028,.038,K[3])*(1.-.95*K[4])*(1.-abs(w.x)/.155),abs(w.x)-.14);
  if(k!=0){c=mix(c,vec3(.01),ss(.030,.015,oj));e=mix(vec3(3.2,.9,.07),vec3(3.2,2.3,1.1),ss(.0,-.022,oj))*ss(.004,-.004,oj)*mix(1.,1.6,K[3]);}}
 if(k==0){float na=length((q-vec2(.052,.925))*vec2(1.,.6))-.012;c=mix(c,vec3(.01),ss(.006,-.002,na));e+=lz*ss(.004,-.006,na)*(.2+K[3]*.8);}
 if(k==6){e+=lz*ss(.010,.004,abs(q.x-.048))*ss(-.98,-1.02,q.y)*ss(-1.26,-1.22,q.y)*ra*.7;}
 return Mat(c,1.,e,.92);}
vec4 luces(vec2 p,float z){vec3 c=vec3(0);float a=0.,r=length(p);vec3 lz=vec3(1.6,.42,.04);
 if(z<-5.&&r<1.)c+=lz*pow(ss(.84,1.,r),2.)*.28*(.6+.9*K[3]);
 vec2 o=vec2(abs(p.x)-.285,p.y-TY-1.06);c+=lz*max(0.,.0035/(dot(o*vec2(.55,1.),o*vec2(.55,1.))+.006)-.06)*.34*(.5+K[3])*(1.-K[4]);
 if(K[3]>.45||K[5]>.01){float f=max(K[5],ss(.45,1.,K[3])*.55)*ss(.05,.5,AB);for(int i=CERO;i<3;i++){float s=float(i)-1.;float k=floor(T*7.+s);vec2 u=vec2(s*.42+.1*(h1(k)-.5),.80*AB+.10+TY*.3),w=vec2(s*.36+.2*(h1(k+4.)-.5),-.80*AB-.08+BY*.3);float g=chispazo(p,u,w,s*7.+20.,.30)*step(z,.1);c+=(vec3(1.9,.62,.10)*g+vec3(1.4,1.1,.7)*g*g*.3)*f*1.2;}}
 if(K[5]>.01){float u=1.-K[5];for(int i=CERO;i<8;i++){float f=float(i);float s=mod(f,2.)*2.-1.;vec2 o=vec2(s*(.98+u*(.25+.35*h1(f))),(h1(f+3.)-.5)*.9+u*.35*h1(f+5.));float l=length(p-o);float R=.06+.16*u;float k=ss(R,.0,l)*(1.-u)*.35*ss(0.,.08,u);c+=vec3(.55,.58,.62)*k;a+=k;}
  for(int i=CERO;i<10;i++){float f=float(i);vec2 v=vec2(h1(f+11.)-.5,.2+h1(f+13.)*.8)*2.2;vec2 o=vec2((h1(f+17.)-.5)*1.4,0.)+v*u-vec2(0,2.2*u*u);float l=dot(p-o,p-o);c+=vec3(2.6,1.0,.2)*halo(sqrt(l),.012,.07)*1.1*ss(1.,.3,u)*ss(.0,.03,u);}}
 return vec4(c,a);}
RAYO_PLACAS

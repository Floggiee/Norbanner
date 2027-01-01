/* Tiburón mecánico: morro afilado, branquias con luz y dos filas de dientes que giran como una sierra.
   K: como el dragón; 6 giro de la sierra */
#define NPL 11
const vec2 V[66]=vec2[66](
 vec2(0,1.78),vec2(.11,1.52),vec2(.25,1.20),vec2(.22,1.03),vec2(.10,.97),vec2(0,.95),
 vec2(.24,1.14),vec2(.34,1.28),vec2(.86,.98),vec2(1.12,.50),vec2(1.02,.44),vec2(.74,.86),
 vec2(.0,1.70),vec2(.018,1.60),vec2(.030,1.42),vec2(.022,1.24),vec2(.010,1.16),vec2(.0,1.16),
 vec2(1.06,-.44),vec2(1.17,-.30),vec2(1.44,-.50),vec2(1.72,-1.06),vec2(1.36,-.86),vec2(1.02,-.64),
 vec2(1.10,.40),vec2(1.20,.46),vec2(1.28,.30),vec2(1.28,.22),vec2(1.20,.24),vec2(1.12,.26),
 vec2(1.13,.20),vec2(1.22,.24),vec2(1.30,.08),vec2(1.29,.00),vec2(1.22,.03),vec2(1.14,.06),
 vec2(1.14,.00),vec2(1.22,.02),vec2(1.29,-.14),vec2(1.27,-.22),vec2(1.21,-.18),vec2(1.13,-.14),
 vec2(0,-1.03),vec2(.50,-.91),vec2(1.00,-.34),vec2(1.10,-.40),vec2(.62,-1.08),vec2(0,-1.27),
 vec2(0,-1.09),vec2(.18,-1.07),vec2(.27,-1.10),vec2(.18,-1.17),vec2(.08,-1.20),vec2(0,-1.20),
 vec2(.28,1.30),vec2(.38,1.44),vec2(.56,1.72),vec2(.62,1.46),vec2(.60,1.20),vec2(.42,1.22),
 vec2(.46,1.10),vec2(.54,1.16),vec2(.66,1.11),vec2(.70,1.04),vec2(.60,1.02),vec2(.50,1.05));
const float PH[11]=float[11](.34,.24,.43,.13,.19,.19,.19,.25,.32,.17,.33);const float PB[11]=float[11](.11,.06,.01,.06,.03,.03,.03,.06,.015,.06,.02);
const int PG[11]=int[11](1,1,1,0,0,0,0,2,2,1,1);const vec3 PV[11]=vec3[11](vec3(0),vec3(0),vec3(0),vec3(1.1,-.45,2.2),vec3(1.1,.33,-1),vec3(1.13,.13,-1),vec3(1.14,-.07,-1),vec3(0),vec3(0),vec3(.4,1.25,-.8),vec3(0));
//PLACAS
/* Una fila de dientes que apunta al centro. */
void sierra(vec2 p,float R,float L,float N,float gi,float h,int m){float r=length(p),a=fract((atan(p.x,p.y)+gi)/TAU*N)-.5;float x=abs(a)*TAU/N*r,w=TAU/N*R*.5,y=R-r;float co=w/L,no=1./sqrt(1.+co*co);float d=max((x-w+y*co)*no,-y);vec2 u=p/max(r,1e-4),t=vec2(u.y,-u.x);pon(d,h,.045,m,normalize(t*sign(a)*1.-u*co),p);}
void prepara(){AB=K[0];TY=mix(-.44,0.,AB);BY=mix(.34,0.,AB);OJ=vec2(K[1],K[2]);VA=.09*sin(T*1.1)+.14*K[3]-.04;}
float alto(vec2 p){placas(p);aroSeg(p,1.10,.055,40.,.11);sierra(p,1.055,.17,26.,K[6],.07,30);sierra(p,1.055,.24,26.,-K[6]*.7+.12,.0,31);piston(p,1.04,.50+TY,-.48+BY);compuertas(p,5.,.20,.98);return gZ;}
Mat mat(vec3 p,inout vec3 n){vec3 ac=vec3(.48,.56,.66),gr=vec3(.15,.165,.20),co=vec3(1.05,.46,.17);vec3 lz=vec3(.08,1.15,2.5);float r=length(p.xy);float fino=ss(.045,.012,PX);
 float ce=cepillado(p.xy);float ra=.5+K[3]*.9;
 if(gM==99)return Mat(vec3(.02),.5,lz*(.55+.45*sin(atan(p.y,p.x)*2.-T*2.4))*ra*1.1,0.);
 if(gM==20){vec3 c=mix(gr,ac*.7,.4)*(.8+.4*ce);float an=fract(atan(p.x,p.y)/TAU*40.)-.5;float pe=length(vec2(an*TAU/40.*1.08,r-1.10))-.014;c=mix(c,gr*.3,ss(.006,.0,abs(pe))*fino);return Mat(c,1.,vec3(0),1.);}
 if(gM==22)return Mat(vec3(.95,.96,1.),1.,vec3(.03),1.);if(gM==23)return Mat(co*.8,1.,vec3(0),1.);
 if(gM>=24){float s=gM==24?1.:-1.;vec3 c=mix(gr,ac,.28)*(.75+.5*ce);float f=-gD;float li=min(abs(f-.13),abs(f-.30));c*=mix(1.,.25,ss(.014,.006,li)*fino);vec3 e=lz*ss(.022,.006,abs(f-.215))*ss(.72,.45,abs(p.x))*(.35+.5*K[3]);c=mix(c,vec3(1.,.97,.92),ss(.045,.02,f)*step(r,.985)*.8);return Mat(c,1.,e,1.);}

 if(gM==30||gM==31){float f=sat((1.05-r)/.2);vec3 c=mix(ac,vec3(1.1,1.12,1.15),gM==30?.85:.25)*(.8+.4*ce);c=mix(c,vec3(1.3),ss(.014,.004,-gD)*.5);return Mat(c,1.,lz*(gM==31?.10:.03)*ra*(1.-f),1.);}
 int k=gM-1;vec2 q=gq.xy;vec3 az=vec3(.10,.24,.36),bl=vec3(.86,.90,.94);vec3 c=(k==7||k==8)?mix(ac,bl,.6):(k==4||k==5||k==6)?gr*1.3:mix(az,ac,.25);if(k==10)c=gr*.6;if(k==2)c=co*vec3(.2,.9,2.);c*=.82+.36*ce;
 c=mix(c,c*1.9+.08,ss(.016,.006,-gD)*.55);c*=mix(1.,.40,ss(.010,.004,abs(-gD-.045))*fino*.7);
 if(k==0)c=mix(c,bl*.9,ss(.03,-.03,q.y-1.05+q.x*.5));if(k==3||k==9)c=mix(c,co*vec3(.15,.8,1.8),ss(.03,.02,-gD)*.5);
 vec3 e=vec3(0);if(k==10){float o=length((q-vec2(.575,1.095)-vec2(OJ.x*sign(p.x),OJ.y)*.014)*vec2(1.,1.25+4.*K[4]))-.040;e=mix(vec3(2.6,2.9,3.),lz*1.3,ss(-.034,-.012,o))*ss(.006,-.004,o)*(.8+K[3]);}
 if(k>=4&&k<=6)e=lz*ss(.012,.004,abs(-gD-.030))*ra*.8*(.5+.5*sin(T*3.-float(k)*.9));if(k==8)e=lz*ss(.010,.004,abs(fract(q.x*18.)-.5)*.05)*step(gD,-.02)*ra*.5;
 if(k==0){float s=max(abs(fract(q.y*14.)-.5)*.07-.008,abs(q.x-.10+.12*(q.y-1.1))-.030);e+=lz*ss(.004,-.002,s)*ss(1.08,1.10,q.y)*ss(1.34,1.32,q.y)*.5*ra;}
 return Mat(c,1.,e,.9);}
vec4 luces(vec2 p,float z){vec3 c=vec3(0);float a=0.,r=length(p);vec3 lz=vec3(.05,.65,1.5);
 if(z<-5.&&r<1.)c+=lz*pow(ss(.84,1.,r),2.)*.28*(.6+.9*K[3]);
 vec2 o=vec2(abs(p.x)-.575,p.y-TY-1.095);c+=lz*max(0.,.0035/(dot(o*vec2(.55,1.),o*vec2(.55,1.))+.006)-.06)*.34*(.5+K[3])*(1.-K[4]);
 if(K[3]>.45||K[5]>.01){float f=max(K[5],ss(.45,1.,K[3])*.55)*ss(.05,.5,AB);for(int i=CERO;i<3;i++){float s=float(i)-1.;float k=floor(T*7.+s);vec2 u=vec2(s*.42+.1*(h1(k)-.5),.80*AB+.10+TY*.3),w=vec2(s*.36+.2*(h1(k+4.)-.5),-.80*AB-.08+BY*.3);float g=chispazo(p,u,w,s*7.+20.,.30)*step(z,.1);c+=(vec3(.15,.85,2.1)*g+vec3(.8,1.1,1.4)*g*g*.3)*f*1.2;}}
 if(K[5]>.01){float u=1.-K[5];for(int i=CERO;i<8;i++){float f=float(i);float s=mod(f,2.)*2.-1.;vec2 o=vec2(s*(.98+u*(.25+.35*h1(f))),(h1(f+3.)-.5)*.9+u*.35*h1(f+5.));float l=length(p-o);float R=.06+.16*u;float k=ss(R,.0,l)*(1.-u)*.35*ss(0.,.08,u);c+=vec3(.55,.58,.62)*k;a+=k;}
  for(int i=CERO;i<10;i++){float f=float(i);vec2 v=vec2(h1(f+11.)-.5,.2+h1(f+13.)*.8)*2.2;vec2 o=vec2((h1(f+17.)-.5)*1.4,0.)+v*u-vec2(0,2.2*u*u);float l=dot(p-o,p-o);c+=vec3(.5,1.6,2.4)*halo(sqrt(l),.012,.07)*1.1*ss(1.,.3,u)*ss(.0,.03,u);}}
 return vec4(c,a);}
RAYO_PLACAS

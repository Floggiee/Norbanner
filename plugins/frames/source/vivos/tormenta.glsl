/* K: 0 cerca, 1-2 ratón, 3 descarga, 4 giro, 5-6 entre qué bornes salta, 7 fuerza del salto */
#define ZMAX .30
#define PASOS 34
#define FRENO .9
#define NB 6.
vec2 BO[6];void prepara(){for(int i=0;i<6;i++){float a=K[4]+float(i)*TAU/NB;BO[i]=vec2(sin(a),cos(a))*1.20;}}
int gM;
float map(vec3 p){float r=length(p.xy),a=atan(p.x,p.y)-K[4];float d=length(vec2(r-1.10,p.z))-.066-.008*sin(a*96.);gM=0;
 float s=abs(mod(a+PI/NB,TAU/NB)-PI/NB)*r;float b=max(abs(length(vec2(r-1.10,p.z))-.070)-.018,s-.085);if(b<d){d=b;gM=1;}
 vec3 q=vec3(s,r-1.10,p.z);b=cono(q,vec3(0,.06,0),vec3(0,.16,.0),.040,.022);if(b<d){d=b;gM=2;}b=length(q-vec3(0,.215,0))-.055;if(b<d){d=b;gM=3;}
 b=length(vec2(r-1.015,p.z-.02))-.018;if(b<d){d=b;gM=4;}return d;}
Mat mat(vec3 p,inout vec3 n){map(p);float f=.5+.5*K[3]+.25*K[0];vec3 e=vec3(.25,.45,1.6);float pa=h1(floor(T*16.))*.5+.6;
 if(gM==0)return Mat(vec3(1.05,.50,.22),1.,e*.05*pa,1.);if(gM==1)return Mat(vec3(.16,.17,.21),1.,vec3(0),1.);if(gM==2)return Mat(vec3(.90,.90,.95),1.3,e*.05,0.);
 if(gM==3)return Mat(vec3(.75,.80,.95),1.,vec3(.7,.9,2.4)*(.35+.9*f*pa)*(.3+.7*pow(sat(n.z),2.)),1.);return Mat(vec3(.02),1.,vec3(.35,.7,2.4)*(.5+.5*sin(atan(p.y,p.x)*3.+T*5.))*f,0.);}
vec4 luces(vec2 p,float z){float r=length(p);vec3 c=vec3(0);vec3 A=vec3(.40,.62,2.1),V=vec3(1.1,.35,2.1);
 for(int i=CERO;i<6;i++){float f=float(i);float k=floor(T*2.6+f*.37);float on=step(.35-.35*K[3],h1(k+f*7.1));float u=K[4]+f*TAU/NB;c+=mix(A,V,h1(f+k))*arcoR(p,u+.03,TAU/NB-.06,1.235,f*5.+k,.30)*on*1.3;
  float l=length(p-BO[i]*1.095);c+=A*halo(l,.05,.26)*.9*(.6+.6*h1(floor(T*16.)+f));}
 /* de un borne a otro, por delante de la foto */
 if(K[7]>.01){int a=int(K[5]),b=int(K[6]);vec2 u=BO[a]*1.095,w=BO[b]*1.095;float g=chispazo(p,u,w,K[5]*3.+K[6],.42);c+=(A*g+vec3(1.3)*g*g*.35)*K[7]*1.5;}
 if(K[0]>.05){vec2 m=vec2(K[1],K[2]);for(int i=CERO;i<6;i++){float d=length(BO[i]-m);float s=ss(1.75,.7,d)*K[0];if(s<.02)continue;float g=chispazo(p,BO[i]*1.095,m,float(i)*9.,.34);c+=(mix(A,V,.35)*g+vec3(1.2)*g*g*.3)*s*1.1;}float l=length(p-m);c+=A*halo(l,.06,.36)*1.2*K[0]*(.7+.5*h1(floor(T*20.)));}
 if(K[3]>.01){for(int i=CERO;i<6;i++){vec2 o=rot(float(i)*1.1)*vec2(.10,0);float g=chispazo(p,BO[i]*1.095,o,float(i)*13.+2.,.40);c+=(A*g+vec3(1.4)*g*g*.35)*K[3]*1.4;}c+=vec3(.8,.9,1.8)*halo(r,.16,1.1)*K[3]*K[3];}
 if(z<-5.&&r<1.)c+=A*pow(ss(.70,1.,r),2.)*.22*(.5+.6*h1(floor(T*12.)));
 float g=max(c.r,max(c.g,c.b));return vec4(c,g*.45);}

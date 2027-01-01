/* La Parca abraza la foto por detrás. K: 0 respira, 1-2 mira, 3 ángulo de la guadaña, 4 tajo (velocidad), 5 dedos, 6 ojos, 7 parpadeo */
#define ZMAX .60
#define PASOS 52
#define FRENO .78
vec3 F0[4],F1[4],F2[4];vec2 GU;
void prepara(){for(int i=0;i<4;i++){float f=float(i),t=1.46+f*.155;float g=.05*sin(K[5]*3.-f*.9)*ss(.3,1.,sin(K[5]*.7));vec2 u=vec2(sin(t),cos(t));F0[i]=vec3(u*1.20,.02);F1[i]=vec3(u*1.075,.185+g);F2[i]=vec3(u*(.80-.045*abs(f-1.3))+vec2(0,-.02*f),.055+g*1.6);}GU=vec2(cos(K[3]),sin(K[3]));}
float gC,gB,gS,gR,gV,gM;
float map(vec3 p){vec3 o=vec3(abs(p.x),p.yz);float re=.012*K[0];gR=length(vec2(length(p.xy)-1.04,p.z))-.030;
 /* capucha y manto */
 vec3 h=p-vec3(K[1]*.03,0,0);float d=elip(h-vec3(0,1.36+re,-.06),vec3(.34,.37,.31));d=smin(d,cono(h,vec3(0,1.52,-.08),vec3(.05,1.74+re,-.20),.20,.05),.10);d=smin(d,cono(o,vec3(.20,1.14,-.14),vec3(.86,.86,-.16),.20,.15),.14);d=smin(d,cono(o,vec3(.86,.86,-.16),vec3(1.16,.20,-.10),.15,.10),.10);
 {float pl=length(p.xy);d+=.016*sin((pl-1.0)*46.+1.6*sin(atan(o.x,p.y)*3.)+n3(p*3.)*3.)*ss(.05,.5,o.x)*ss(1.42,1.15,p.y)+.008*(n3(p*6.)-.5);}
 gV=elip(h-vec3(0,1.315+re,.17),vec3(.205,.270,.27));d=smax(d,-gV,.03);gC=d;
 /* cráneo al fondo */
 vec3 s=vec3(abs(h.x-K[1]*.02),h.y-1.33-re-K[2]*.01,h.z);float k=elip(s-vec3(0,.03,-.02),vec3(.150,.165,.150));k=smin(k,elip(s-vec3(0,-.12,.03),vec3(.088,.085,.09)),.05);k=smin(k,elip(s-vec3(.085,-.045,.085),vec3(.055,.030,.045)),.03);k=smax(k,-elip(s-vec3(.066,.018,.140),vec3(.046,.042,.075)),.02);k=smax(k,-elip(s-vec3(.0,-.052,.150),vec3(.020,.034,.05)),.012);gB=k;
 /* dedos de hueso */
 if(length(o.xy-vec2(1.02,-.12))<.62)for(int i=CERO;i<4;i++){gB=min(gB,min(cono(o,F0[i],F1[i],.026,.020),cono(o,F1[i],F2[i],.021,.009)));gB=smin(gB,length(o-F1[i])-.032,.015);gB=smin(gB,length(o-F0[i])-.036,.02);gB=smin(gB,length(o-mix(F1[i],F2[i],.52))-.021,.01);}
 /* guadaña: el palo pasa por detrás; la hoja sigue el aro */
 vec2 g=vec2(dot(p.xy,GU),dot(p.xy,vec2(-GU.y,GU.x)));gM=max(length(vec2(g.x-.10*sin(g.y*1.4),p.z+.24))-.026,abs(g.y+.04)-1.56);
 float r=length(g),t=atan(g.x-.02,g.y);/* 0 en la punta del palo */float x=t/1.25;float w=.115*pow(sat(1.-x),.65);float c=1.44-.16*x*x;float b=max(max(abs(r-c)-w,-t-.06),t-1.25);b=max(b,abs(p.z+.06-.16*sat(x))-.006-.020*sat((r-c+w)/(.1+w)));gS=b*.8;
 return min(min(min(gC,gB),min(gS,gM)),gR);}
Mat mat(vec3 p,inout vec3 n){float d=map(p);float u=n3(p*8.)*.6+n3(p*22.)*.4;
 if(gR<=d+.0005)return Mat(vec3(.26,.27,.30)*(.7+.5*u),1.,vec3(.0,.05,.035),.9);
 if(gS<=d+.0005){return Mat(mix(vec3(.80,.85,.90),vec3(.30,.26,.25),ss(.5,.72,u)*.7),1.,vec3(.02,.05,.045)+vec3(.1,.5,.4)*sat(K[4])*.4,.95);}
 if(gM<=d+.0005)return Mat(vec3(.16,.095,.055)*(.5+u),.5,vec3(0),0.);
 if(gB<=d+.0005){float de=p.y>.9?1.:0.;vec3 c=mix(vec3(.80,.74,.60),vec3(.34,.25,.15),ss(.42,.66,u));vec3 em=vec3(0);if(de>.5){c*=.50;vec3 s=vec3(abs(p.x-K[1]*.05),p.y-1.33-.012*K[0]-K[2]*.01,p.z);float e=length((s.xy-vec2(.066,.018))/vec2(1.,1.-.9*K[7]));em=vec3(.15,2.1,1.35)*(halo(e,.012,.07)*1.4+ss(.016,.008,e)*1.5)*K[6];c=mix(c,vec3(.01),ss(.055,.040,e));float di=abs(fract(s.x*34.)-.5);c*=mix(1.,.25,ss(.12,.0,di)*ss(.03,.018,abs(s.y+.135)));}return Mat(c,.5,em,0.);}
 float in_=ss(.03,-.02,gV);vec3 c=mix(vec3(.040,.042,.055),vec3(.075,.080,.10),u);c*=mix(1.,.15,in_);return Mat(c,.25,vec3(.0,.10,.07)*in_*K[6]*.4,0.);}
vec4 luces(vec2 p,float z){vec3 c=vec3(0);float a=0.,r=length(p);
 /* ánimas que suben y un brillo verdoso en el cristal */
 for(int i=CERO;i<7;i++){float f=float(i),v=.10+.07*h1(f),u=fract(T*v+h1(f+4.)),s=i%2==0?1.:-1.;if(z<.0){float b=s*(1.06+.30*h1(f+8.)),y0=-1.5+u*2.7,v=(y0-p.y)/.62;float x=p.x-b-.09*sin((y0-v*.62)*5.+f*3.)-.03*v*sin(v*13.-T*4.+f);float an=.030*(1.-.6*sat(v));float k=v<1.?exp(-x*x/(an*an))*exp(-pow(max(-v,0.)*.62/.028,2.))*pow(1.-sat(v),1.6):0.;c+=vec3(.12,.95,.66)*k*ss(0.,.15,u)*ss(1.,.7,u)*.8;}}
 if(z<-5.&&r<1.)c+=vec3(.03,.45,.30)*pow(ss(.68,1.,r),2.)*.30;
 /* estela del tajo */
 if(K[4]>.03){vec2 g=vec2(dot(p,GU),dot(p,vec2(-GU.y,GU.x)));float t=mod(-atan(g.x,g.y)+.3,TAU)/2.6;float k=ss(1.62,1.45,r)*ss(1.02,1.3,r)*pow(1.-sat(t),1.5)*ss(0.,.10,t)*sat(K[4]);c+=vec3(.25,1.3,.92)*k*k*.8;a=max(a,k*.15);}
 return vec4(c,a);}

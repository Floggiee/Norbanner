/* Tu foto es una luna. K: 0-3 ángulo de cada nave; 4 disparo (0-1, <0 nada); 5 edad de la explosión; 6-8 dónde; 9 prisa; 10 cuál dispara */
#define ZMAX 1.5
#define PASOS 54
#define FRENO .9
#define RO 1.36
vec3 NP[4],NF[4],NU[4],NS[4];
vec3 orb(int i,float a){vec3 u,v;if(i<2){u=normalize(vec3(.94,.34,.0));v=normalize(vec3(.10,-.28,.95));}else if(i==2){u=normalize(vec3(.50,-.86,.0));v=normalize(vec3(.30,.17,-.94));}else{u=normalize(vec3(.98,-.18,.0));v=normalize(vec3(-.06,-.34,-.94));}float R=i==3?1.24:i==1?RO-.03:RO;return (u*cos(a)+v*sin(a))*R;}
void prepara(){for(int i=0;i<4;i++){float a=K[i];vec3 p=orb(i,a),q=orb(i,a+.02);NP[i]=p;NF[i]=normalize(q-p);vec3 u=normalize(p);float b=(i==2?.5:.25)*sin(T*1.3+float(i)*2.);vec3 s=cross(NF[i],u);NU[i]=u*cos(b)+s*sin(b);NS[i]=cross(NF[i],NU[i]);}}
float gC,gE;int gN;vec3 gq;
/* Caza propio: casco de dardo, alas en flecha hacia delante y dos motores. */
float nave(vec3 q,int k){float d;vec3 o=vec3(q.xy,abs(q.z));
 if(k==2||k==1){/* interceptor: alas caídas y morro doble */d=cono(o,vec3(.17,-.005,.018),vec3(-.09,.0,.02),.010,.034);d=min(d,elip(q-vec3(-.01,.030,0),vec3(.065,.026,.026)));float w=max(max(abs(o.y+.02+o.z*.35)-.007,-(o.x+.13-o.z*.18)),max(o.x-.05+o.z*.62,o.z-.20));d=min(d,w);d=min(d,cono(o,vec3(.10,-.09,.195),vec3(-.13,-.09,.195),.007,.013));d=min(d,cono(o,vec3(-.05,.01,.055),vec3(-.14,.01,.055),.026,.022));}
 else{d=cono(o,vec3(.20,.0,0),vec3(-.10,.008,0),.008,.040);d=min(d,elip(q-vec3(.03,.032,0),vec3(.060,.022,.020)));float w=max(max(abs(o.y)-.007,-(o.x+.10-o.z*.50)),max(o.x-.01-o.z*.28,o.z-.21));d=min(d,w);d=min(d,cono(o,vec3(.15,.0,.205),vec3(-.05,.0,.205),.006,.012));d=min(d,cono(o,vec3(-.04,.016,.06),vec3(-.14,.016,.06),.028,.022));d=min(d,max(max(abs(o.z-.03-.25*(q.y-.02))-.006,abs(q.y-.065)-.045),abs(q.x+.10+.5*(q.y-.02))-.035));}
 return d;}
float map(vec3 p){gC=9.;gN=0;for(int i=CERO;i<4;i++){vec3 q=p-NP[i];float l=length(q);float d=l-.40;if(d<.06){q=vec3(dot(q,NF[i]),dot(q,NU[i]),dot(q,NS[i]))/1.35;d=nave(q,i)*1.35;if(d<gC)gq=q;}if(d<gC){gC=d;gN=i;}}return gC;}
Mat mat(vec3 p,inout vec3 n){map(p);vec3 q=gq;bool m=gN==2||gN==1;vec3 b=m?vec3(.20,.21,.25):vec3(.72,.74,.78),a=gN==0?vec3(.05,.28,.75):gN==3?vec3(.95,.45,.05):vec3(.75,.03,.03);
 vec3 c=b*(.85+.3*h2(floor(q.xz*60.)));float z=abs(q.z);c=mix(c,a,ss(.012,.004,abs(z-.13))+step(.19,z)*.8+ss(.02,.01,abs(q.x-.10))*.9);if(length((q-vec3(m?-.01:.03,.045,0))/vec3(1.2,.5,.45))<.050)c=vec3(.02,.05,.09);
 vec3 e=vec3(0);float mo=step(q.x,-.125);e=(m?vec3(2.6,.35,.10):vec3(.35,1.3,2.8))*mo;e+=vec3(2.2,1.2,.5)*max(0.,.05/(K[5]*K[5]*4.+.02)-.1)*exp(-4.*length(p-vec3(K[6],K[7],K[8])));return Mat(c,1.2,e,.35);}
vec4 luces(vec2 p,float z){vec3 c=vec3(0);float r=length(p),a=0.;bool tapa=z>-5.;
 /* luna: borde en sombra, aire azul y estrellas */
 if(r<1.){if(!tapa){float li=dot(normalize(vec3(p,sqrt(max(0.,1.-r*r)))),normalize(vec3(-.55,.55,.62)));a=.62*ss(.35,-.35,li)*ss(.35,1.,r);c+=vec3(.12,.35,.9)*pow(ss(.72,1.,r),3.)*.55*sat(li+.45);}}
 else{float d=r-1.;float li=.55+.45*dot(p/r,normalize(vec2(-.7,.7)));c+=vec3(.14,.42,1.1)*(exp(-d*13.)*.95+exp(-d*60.)*1.1)*li*(tapa?.0:1.);
  if(!tapa){vec2 g=p*5.,i=floor(g);vec2 o=(vec2(h2(i),h2(i+7.))-.5)*.7;float s=step(.62,h2(i+3.))*ss(1.75,1.55,r);c+=vec3(.9,.95,1.2)*s*max(0.,.0022/(dot(g-i-.5-o,g-i-.5-o)+.0016)-.06)*(.55+.45*sin(T*2.+h2(i)*40.))*.6;}}
 /* estelas de los motores */
 for(int i=CERO;i<4;i++){bool m=i==2||i==1;vec3 col=m?vec3(1.9,.30,.07):vec3(.12,.75,2.1);for(int j=CERO;j<16;j++){float k=float(j)/16.;vec3 q=orb(i,K[i]-.13-k*(.42+.35*K[9]));if((q.z<0.&&r<1.)||q.z<z-.05)continue;float l=dot(p-q.xy,p-q.xy);float w=.0009*(1.-k);c+=col*(1.-k)*(1.-k)*max(0.,w/(l+.0006)-.03)*.42;}}
 /* disparos: del que persigue al perseguido */
 if(K[4]>=0.){int de=K[10]<.5?1:3;for(int j=CERO;j<4;j++){float u=K[4]*1.9-float(j)*.20;if(u<0.||u>1.)continue;for(int s=CERO;s<2;s++){vec3 x=orb(de,K[de]+.10+u*.85)+NS[de]*(s==0?.22:-.22)*(de==3?1.:.9);vec3 y=orb(de,K[de]+.10+u*.85+.11)+NS[de]*(s==0?.22:-.22)*(de==3?1.:.9);if((x.z<0.&&r<1.)||x.z<z-.05)continue;vec2 e=y.xy-x.xy,w=p-x.xy;float h=sat(dot(w,e)/(dot(e,e)+1e-5));float l=length(w-e*h);c+=(de==1?vec3(2.4,.20,.10):vec3(.25,2.3,.55))*halo(l,.012,.10)*1.3+vec3(1.5)*ss(.012,.004,l);}}}
 /* explosión */
 if(K[5]<1.2){float u=K[5];vec2 q=p-vec2(K[6],K[7]);if(!(K[8]<0.&&r<1.)){float l=length(q);float R=.34*(1.-exp(-u*6.));float n=n3(vec3(q*9.,u*4.))*.6+n3(vec3(q*21.,u*7.))*.4;float k=ss(R,R*.25,l+(n-.5)*.30*R/.34)*exp(-u*3.2);c+=mix(vec3(1.5,.18,.02),vec3(3.2,2.,.8),k)*k*2.;a=max(a,k*.8);c+=vec3(.6,.8,1.4)*ss(.030,.0,abs(l-u*.75))*exp(-u*4.)*1.2;
   for(int i=CERO;i<12;i++){float f=float(i),t=h1(f+2.)*TAU;vec2 o=vec2(cos(t),sin(t))*(.25+.75*h1(f+9.))*(1.-exp(-u*3.))*.9;float d=dot(q-o,q-o);c+=vec3(2.6,1.2,.35)*halo(sqrt(d),.012,.07)*1.1*ss(1.1,.1,u);}}}
 return vec4(c,a);}

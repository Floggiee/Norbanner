/* Vistos desde arriba. K: pez 1 = 0 x,1 y,2 rumbo,3 aleteo,4 curva; pez 2 = 5..9; 10 onda, 11-12 dónde */
#define ZMAX .40
#define PASOS 40
#define FRENO .75
vec2 D1,D2;void prepara(){D1=vec2(cos(K[2]),sin(K[2]));D2=vec2(cos(K[7]),sin(K[7]));}
float gC,gF;vec3 gq;
/* De la barra al pez, con la espalda recta. */
vec3 pez(vec3 p,int i){vec2 o=p.xy-vec2(K[i],K[i+1]);vec2 d=i==0?D1:D2;vec2 q=vec2(dot(o,d),dot(o,vec2(-d.y,d.x)))/.96;float x=q.x;float A=.012+.11*pow(sat(.28-x),1.6);q.y-=-K[i+4]*.0+K[i+4]*x*x*(x<0.?1.:-.35)*1.3+A*sin(K[i+3]+x*6.5);return vec3(q,(p.z-.15)/.96);}
vec2 uno(vec3 q,float ph){float x=q.x;float b=length(q-vec3(-.05,0,0))-.62;if(b>.22)return vec2(b);
 float s=sat((x+.42)/.78);float w=.108*pow(sin(PI*pow(s,.72)*.965+.02),.72)+.012;float d=length(vec3(x-clamp(x,-.42,.33),q.y,q.z*.95))-w;d=max(d,-.05);
 d=smin(d,length(vec3(x-.315,q.y,q.z))-.045,.05);
 vec3 o=vec3(x,abs(q.y),q.z);float f=9.;
 /* cola en abanico */
 float t=-(x+.37);float cw=.020+t*.62-t*t*.35;float co=max(max(abs(q.y)-cw,-t),t-(.25+.10*sat(abs(q.y)*8.)-.05*ss(.05,.0,abs(q.y))));f=max(co,abs(q.z+.01*sin(t*20.))-.007);
 float fl=.25*sin(ph*.5);vec2 a=rot(-.75+fl)*(o.xy-vec2(.15,.075));float al=max(length(a*vec2(1.,1.)-vec2(-.02,.10))-.105,-(a.y+.0));al=max(al,-.02);f=min(f,max(al,abs(q.z+.03)-.006));
 a=rot(-.95)*(o.xy-vec2(-.13,.055));f=min(f,max(length(a-vec2(0,.05))-.055,abs(q.z+.03)-.005));
 f=min(f,max(max(abs(q.y)-.007,abs(x+.04)-.15),abs(q.z-.10)-.045*(1.-sat((x+.04)/.15+.5)*.6)));
 return vec2(d,f);}
float gW;int gP;
float map(vec3 p){vec3 a=pez(p,0),b=pez(p,5);vec2 u=uno(a,K[3]),v=uno(b,K[8]);bool k=min(u.x,u.y)<min(v.x,v.y);vec2 w=k?u:v;gP=k?0:1;gq=k?a:b;gC=w.x;gF=w.y;gW=length(vec2(length(p.xy)-1.035,p.z))-.030;return min(min(smin(gC,gF,.012)*.96,9.),gW);}
Mat mat(vec3 p,inout vec3 n){float d=map(p);if(gW<=d+.0005){float a=atan(p.y,p.x);return Mat(vec3(.55,.85,1.),1.,vec3(.0,.06,.10)*(.6+.4*sin(a*3.+T)),1.);}
 vec3 q=gq;float m=n3(vec3(q.xy*vec2(7.,9.)+float(gP)*13.7,2.5));float m2=n3(vec3(q.xy*vec2(6.,8.)+float(gP)*5.1+40.,7.5));
 vec3 bl=vec3(.95,.93,.90),ro=vec3(.90,.085,.012),ne=vec3(.012,.013,.02),or=vec3(1.05,.50,.04);vec3 c;
 if(gP==0){c=mix(bl,ro,ss(.50,.56,m+.10*ss(.2,.3,q.x)));}else{c=mix(or,ne,ss(.50,.56,m2));c=mix(c,or,ss(.24,.30,q.x)*.8);}
 if(gF<gC){vec3 f=gP==0?mix(bl,ro,.25):mix(or,ne,.15);float ra=sin(atan(q.y,-(q.x+.30))*60.)*.5+.5;float t=-(q.x+.37);f*=mix(1.,.72+.36*ra,ss(.03,.01,PX));return Mat(f*.95,.5,f*.10,0.);}
 float fino=ss(.030,.010,PX);vec4 e=escama(vec2(q.y*26.,-q.x*20.));float lo=ss(.24,.18,q.x);c*=mix(1.,mix(1.08,.62,ss(.55,1.,e.w)),fino*lo);
 float oj=length(vec2(q.x-.285,abs(q.y)-.066))-.015;c=mix(c,vec3(.01),ss(.005,-.002,oj));
 return Mat(c,1.3,vec3(0),0.);}
vec4 luces(vec2 p,float z){vec3 c=vec3(0);float r=length(p);if(z>-5.)return vec4(0);
 if(r<1.01){float n=n3(vec3(p*3.2,T*.45)),m=n3(vec3(p*3.2+n*1.5,T*.35+9.));float k=pow(1.-abs(m*2.-1.),9.);c+=vec3(.25,.55,.70)*k*.16*ss(.25,1.,r);
  if(K[10]<2.){float l=length(p-vec2(K[11],K[12]));for(int i=0;i<2;i++){float R=K[10]*1.1-float(i)*.16;if(R>0.)c+=vec3(.6,.85,1.)*ss(.035,.0,abs(l-R))*exp(-K[10]*2.2)*.6;}}}
 return vec4(c,0);}

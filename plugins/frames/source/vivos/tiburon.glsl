/* K: 0 x, 1 y, 2 rumbo, 3 cola, 4 boca, 5 salto, 6 ángulo, 7 salpica, 8 curva */
#define ZMAX .50
#define PASOS 50
#define FRENO .78
vec2 D;void prepara(){D=vec2(cos(K[2]),sin(K[2]));}
float gC,gF,gW,gD;vec3 gq;
vec3 suyo(vec3 p){vec2 o=p.xy-vec2(K[0],K[1]);vec2 q=vec2(dot(o,D),dot(o,vec2(-D.y,D.x)));q.y+=q.x*q.x*.40*step(.01,K[8]);float z=p.z-.08-.10*K[5];float x=q.x/1.24;z-=(.02+.20*pow(sat(.15-x),1.5))*sin(K[3]+x*5.);return vec3(q,z)/1.24;}
float aleta(vec3 q,vec2 a,vec2 b,vec2 c,float g){/* triángulo fino */vec2 e0=b-a,e1=c-b,e2=a-c,v0=q.xy-a,v1=q.xy-b,v2=q.xy-c;vec2 p0=v0-e0*sat(dot(v0,e0)/dot(e0,e0)),p1=v1-e1*sat(dot(v1,e1)/dot(e1,e1)),p2=v2-e2*sat(dot(v2,e2)/dot(e2,e2));float s=sign(e0.x*e2.y-e0.y*e2.x);vec2 d=min(min(vec2(dot(p0,p0),s*(v0.x*e0.y-v0.y*e0.x)),vec2(dot(p1,p1),s*(v1.x*e1.y-v1.y*e1.x))),vec2(dot(p2,p2),s*(v2.x*e2.y-v2.y*e2.x)));float t=-sqrt(d.x)*sign(d.y);return length(max(vec2(t,abs(q.z)-g),0.))+min(max(t,abs(q.z)-g),0.)-.012;}
float map(vec3 p){vec3 q=suyo(p);gq=q;float b=length(q)-.74;gW=length(vec2(length(p.xy)-1.04+.003*sin(atan(p.y,p.x)*9.+T*3.),p.z))-.034;
 if(b>.22){gC=gF=b;gD=9.;return min(b*1.24,gW);}
 float x=q.x,s=sat((x+.50)/1.02);float w=.145*pow(sin(PI*pow(s,.62)*.97+.03),.85)+.010;vec3 o=vec3(x-clamp(x,-.50,.46),q.y-.02*ss(.2,.5,x),q.z*1.12);gC=length(o)-w;
 /* boca: una cuña bajo el morro */
 float ab=K[4];vec2 m=q.xy-vec2(.20,-.035);float an=.10+.60*ab;vec2 mu=rot(.30)*m;float cu=max(-mu.x,abs(rot(-.0)*mu).y-mu.x*tan(an*.5)-.004);if(ab>.02){gC=smax(gC,-cu,.015);vec2 l=rot(an*.5+.30)*m;}
 if(ab>.02){vec2 P=vec2(.16,-.035),v=rot(.30+an*.5)*vec2(1,0);v=vec2(cos(.30+an*.5),-sin(.30+an*.5));vec3 h=vec3(q.xy,abs(q.z));float j=cono(h,vec3(P+v*.02-vec2(0,.03),.030),vec3(P+v*.235-vec2(0,.014),.012),.040,.022);gC=smin(gC,j,.03);}
 float t=9.;if(ab>.05){vec3 h=vec3(q.xy,abs(q.z));for(int i=CERO;i<4;i++){float f=float(i);float X=.24-f*.052;vec2 u=vec2(X,X*tan(an*.5)),v=vec2(X,-X*tan(an*.5));mat2 R=rot(-.30);vec2 P=vec2(.20,-.035);float z=.075-.012*(3.-f)*.6;t=min(t,cono(h,vec3(P+R*(u+vec2(0,.012)),z*.9),vec3(P+R*(u-vec2(-.006,.030)),z*.9),.013,.001));t=min(t,cono(h,vec3(P+R*(v-vec2(0,.012)),z*.85),vec3(P+R*(v+vec2(.006,.026)),z*.85),.012,.001));}}gD=t;
 gF=aleta(q,vec2(.06,.10),vec2(-.13,.33),vec2(-.15,.09),.008);gF=min(gF,aleta(q,vec2(-.42,.02),vec2(-.68,.26),vec2(-.56,.0),.006));gF=min(gF,aleta(q,vec2(-.44,.0),vec2(-.62,-.17),vec2(-.54,.02),.006));
 vec3 h=vec3(q.xy,abs(q.z));h.yz=rot(-.75)*(h.yz-vec2(-.05,.07));gF=min(gF,aleta(h,vec2(.14,.02),vec2(-.10,-.26),vec2(-.03,.02),.007));gF=min(gF,aleta(q,vec2(-.28,-.05),vec2(-.40,-.14),vec2(-.38,-.03),.005));
 gC*=1.24;gF*=1.24;gD*=1.24;return min(min(smin(gC,gF,.03),gD),gW);}
Mat mat(vec3 p,inout vec3 n){float d=map(p);if(gW<=d+.0005){return Mat(vec3(.40,.75,.95),1.,vec3(0,.05,.09),1.);}
 if(gD<=d+.0005)return Mat(vec3(.98,.97,.92),1.,vec3(.05),0.);vec3 q=gq;
 vec3 az=vec3(.085,.17,.25),bl=vec3(.86,.89,.90);float li=q.y+.030+.012*sin(q.x*18.)+.03*ss(.1,.5,q.x);vec3 c=mix(bl,az,ss(-.012,.014,li));c*=.85+.3*n3(q*18.);c=mix(c,az*.5,ss(.02,.12,q.y)*.5);
 if(gF<gC-.002)c=mix(az*.9,az*.5,ss(.1,.3,abs(q.y)));
 float g=0.;for(int i=0;i<4;i++)g=max(g,ss(.007,.002,abs(q.x-.12-float(i)*.026+q.y*.25))*ss(.06,.045,abs(q.y+.0)));c*=1.-.65*g*ss(.05,.02,PX);
 if(K[4]>.02){vec2 m=rot(.30)*(q.xy-vec2(.20,-.035));float an=.10+.60*K[4];float cu=max(-m.x,abs(m.y)-m.x*tan(an*.5)-.006);c=mix(c,vec3(.45,.03,.05),ss(.010,-.004,cu)*ss(.095,.085,abs(q.z)));}
 float e=length(q.xy-vec2(.315,.050))-.019;c=mix(c,vec3(.005),ss(.005,-.003,e));vec3 em=vec3(1.)*ss(.006,.002,length(q.xy-vec2(.320,.056)));
 return Mat(c,1.2,em,0.);}
vec4 luces(vec2 p,float z){vec3 c=vec3(0);float a=0.;if(K[7]<1.1){float u=K[7];for(int i=CERO;i<12;i++){float f=float(i);float t=K[6]-.5+h1(f)*.6;vec2 d=vec2(sin(t),cos(t));vec2 v=d*(.5+h1(f+2.)*.7)+vec2(-d.y,d.x)*(h1(f+4.)-.5)*1.1;vec2 o=d*1.08+v*u-d*u*u*.9;float l=length(p-o);float r=.030*(1.-u)*(.5+h1(f+7.));float k=ss(r+PX,r-PX,l)*step(z,.2);c+=vec3(.55,.85,1.)*k;a+=k*.9;}}
 return vec4(c,a);}

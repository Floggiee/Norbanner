/* Una mano de metal oxidado con cuchillas. K: 0-1 dónde está, 2-5 golpecitos, 6 edad del arañazo, 7-8 de dónde, 9-10 hasta dónde, 11 fuerza */
#define ZMAX .75
#define PASOS 50
#define FRENO .8
vec3 BA[4],JU[4],ME[4],PU[4];vec2 RA[4];
void prepara(){for(int i=0;i<4;i++){float f=float(i),t=-.46+f*.36;float tp=K[2+i];vec2 o=vec2(K[0],K[1]);vec2 b=vec2(sin(t)*.56+.10,1.50-.10*abs(f-1.4))+o;BA[i]=vec3(b,.16);
  vec2 d=normalize(vec2(sin(t)*.62,-1.));vec2 l=vec2(0);JU[i]=vec3(b+d*.20,.40+tp*.05);ME[i]=vec3(b+d*.38,.34+tp*.12);PU[i]=vec3(b+d*(1.02-.10*abs(f-1.3)),.06+tp*.34);RA[i]=PU[i].xy-o;}}
float gH,gC,gR,gN;float gt;
float map(vec3 p){gH=9.;gC=9.;gN=9.;gR=length(max(abs(vec2(length(p.xy)-1.05,p.z))-vec2(.020,.03),0.))-.022-.006*n1(atan(p.y,p.x)*14.,3.);vec2 o=vec2(K[0],K[1]);
 if(p.y-o.y<.15)return gR;
 for(int i=CERO;i<4;i++){float h;gH=min(gH,min(cono(p,BA[i],JU[i],.070,.060),cono(p,JU[i],ME[i],.058,.044)));gN=min(gN,min(length(p-JU[i])-.074,length(p-ME[i])-.052));
  /* hoja: filo por un lado, plana */
  vec3 v=PU[i]-ME[i],w=p-ME[i];float L=length(v);v/=L;h=dot(w,v);vec3 s=normalize(cross(v,vec3(0,0,1))),u=cross(s,v);float x=dot(w,s),z=dot(w,u),t=sat(h/L);float an=.060*pow(1.-t,.55)+.002;x-=-.03*sin(t*2.6);float d=max(max(abs(x)-an,(abs(z)+ (an-x*.0-abs(x))*-.16)-.012+.000),max(-h-.02,h-L));d=max(d,abs(z)-.016*(1.-t*.6)-.0);if(d<gC){gC=d;gt=x/an;}}
 vec3 q=p-vec3(o,0);float pa=elip(q-vec3(.12,1.62,.10),vec3(.40,.24,.15));pa=smin(pa,cono(q,vec3(.16,1.66,.08),vec3(.34,2.2,.0),.22,.20),.08);gH=smin(gH,pa,.04);return min(min(gH,gN),min(gC*.8,gR));}
Mat mat(vec3 p,inout vec3 n){float d=map(p);float ox=n3(p*7.)*.6+n3(p*19.)*.4,fi=n3(p*60.);
 if(gR<=d+.0006){float a=atan(p.y,p.x);vec3 c=mix(vec3(.10,.085,.08),vec3(.34,.13,.05),ss(.45,.65,ox));float br=ss(.56,.72,n3(vec3(p.xy*5.,T*.25)));return Mat(c,.9,vec3(1.5,.22,.02)*br*.45,.6);}
 if(gC*.8<=d+.0006){vec3 c=mix(vec3(.80,.83,.88),vec3(.42,.20,.10),ss(.58,.74,ox)*.8);c=mix(c,vec3(1.3),ss(.55,.9,gt)*.5);c=mix(c,vec3(.30,.01,.01),ss(.52,.66,n3(p*11.+4.))*ss(.9,.2,length(p.xy))*.9);return Mat(c,1.,vec3(.01),.9);}
 if(gN<=gH)return Mat(mix(vec3(.72,.52,.30),vec3(.30,.13,.06),ss(.4,.65,ox)),1.,vec3(0),.9);
 vec3 c=mix(vec3(.17,.10,.065),vec3(.36,.17,.08),ss(.42,.62,ox))*(.75+.5*fi);float co=abs(fract(p.y*9.+p.x*3.)-.5);c*=mix(.45,1.,ss(.03,.07,co));n=normalize(n+(vec3(fi,n3(p*60.+7.),.5)-.5)*.35);return Mat(c,.45,vec3(0),.15);}
vec4 luces(vec2 p,float z){vec3 c=vec3(0);float a=0.,r=length(p);if(K[6]<2.6&&r<1.&&z<.05){/* arañazos al rojo */
  vec2 A=vec2(K[7],K[8]),B=vec2(K[9],K[10]);for(int i=CERO;i<4;i++){vec2 u=RA[i]+A,v=RA[i]+mix(A,B,sat(K[11])),e=v-u,w=p-u;float L=length(e)+1e-4;float h=sat(dot(w,e)/(L*L));float x=dot(w,vec2(-e.y,e.x))/L+(n1(h*9.+float(i)*5.,2.)-.5)*.030;float l=length(vec2(x,length(w-e*h)>abs(x)+.03?length(w-e*h):0.));float an=.020*sin(PI*sat(h*.92+.06))+.003;float k=ss(an+PX,an-PX*.5,l)*step(.02,L);float vi=exp(-K[6]*1.1)*ss(2.6,1.9,K[6]);c+=vec3(2.6,.55,.05)*(k*vi+halo(l,.016,.12)*vi*.8);c+=vec3(1.8,1.4,.9)*ss(an*.5+PX,0.,l)*exp(-K[6]*4.)*step(.02,L);a=max(a,k*ss(2.6,1.6,K[6])*.85);}}
 if(K[11]>.02&&K[11]<.99){for(int i=CERO;i<12;i++){float f=float(i);int j=i/3;vec2 o=RA[j]+vec2(K[0],K[1]);float u=fract(T*5.+h1(f));vec2 v=vec2(h1(f+3.)-.5,.3+h1(f+5.)*.8);o+=v*u*.45-vec2(0,.3*u*u);c+=vec3(2.6,1.3,.35)*halo(length(p-o),.012,.07)*(1.-u)*1.3;}}
 float an=atan(p.y,p.x);float h=humo(p*2.2-vec2(0,T*.45),T*.15);float ni=ss(.36,.80,h)*ss(1.62,1.0,r)*ss(.96,1.06,r);if(z<-5.){c+=vec3(.20,.045,.02)*ni*(.6+ss(1.4,1.,r));a=max(a,ni*.45);}
 return vec4(c,a);}

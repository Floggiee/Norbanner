#define PROPIO
/* Placas vistas de frente: la altura de la más alta en cada punto, sin buscarla a pasos.
   gS dice a qué distancia está la más cercana, para la sombra. */
float AB,TY,BY,VA;vec2 OJ;float gD,gS,gZ;int gM;vec3 gq;vec2 gG;
void pon(float d,float h,float b,int m,vec2 g,vec2 q){gS=min(gS,d);if(d<0.){float z=h+min(-d,b);if(z>gZ){gZ=z;gM=m;gD=d;gG=-d<b?g:vec2(0);gq=vec3(q,z);}}}
void placas(vec2 p){vec2 a=vec2(abs(p.x),p.y);float sx=p.x<0.?-1.:1.;gZ=-9.;gS=9.;gM=0;
 for(int k=CERO;k<NPL;k++){vec2 q=a-vec2(0,PG[k]==1?TY:PG[k]==2?BY:0.);float gi=PV[k].z*VA;if(PV[k].z!=0.)q=rot(gi)*(q-PV[k].xy)+PV[k].xy;
  int o=k*6;float d=99.,s=1.;vec2 vj=V[o+5],ce=vec2(0);for(int i=CERO;i<6;i++){vec2 vi=V[o+i],e=vj-vi,w=q-vi,c=w-e*sat(dot(w,e)/dot(e,e));float l=dot(c,c);/* la línea del espejo no es un borde */if(abs(vi.x)+abs(vj.x)>.001&&l<d){d=l;ce=c;}bvec3 t=bvec3(q.y>=vi.y,q.y<vj.y,e.x*w.y>e.y*w.x);if(all(t)||all(not(t)))s=-s;vj=vi;}
  d=s*sqrt(d);vec2 g=rot(-gi)*(ce/max(length(ce),1e-5)*s);g.x*=sx;pon(d+.006,PH[k],PB[k],k+1,g,q);}}
void aroSeg(vec2 p,float R,float w,float N,float h){float r=length(p),an=atan(p.x,p.y)/TAU*N,fa=fract(an)-.5;float se=abs(fa)*TAU/N*r-.5*TAU/N*R+.012,ra=abs(r-R)-w;vec2 u=p/max(r,1e-4);pon(max(ra,se),h,.022,20,ra>se?u*sign(r-R):vec2(u.y,-u.x)*sign(fa),p);}
void carril(vec2 p){float y=(length(p)-1.012)/.016;if(abs(y)<1.)pon(-.001,.06+.016*sqrt(1.-y*y),0.,21,vec2(0),p);}
void piston(vec2 p,float X,float y1,float y0){float x=abs(p.x)-X,md=mix(y1,y0,.52);if(p.y<y1&&p.y>y0){bool ca=p.y<md;float R=ca?.040:.022;gS=min(gS,abs(x)-R);if(abs(x)<R){float z=.13+sqrt(R*R-x*x);if(z>gZ){gZ=z;gM=ca?23:22;gD=p.y-md;gG=vec2(x/max(z-.13,.004)*sign(p.x),0);}}}}
/* Dos compuertas dentadas: n dientes por unidad, k de alto, H hasta dónde se abren. */
void compuertas(vec2 p,float n,float k,float H){float r=length(p),h=H*AB+.004,f=fract(p.x*n)-.5,c=(abs(f)*2.-.5)*k,dp=sign(f)*2.*n*k,cu=(1.-p.x*p.x)*.06*AB;vec2 u=p/max(r,1e-4);float no=1./sqrt(1.+dp*dp);
 float d=-(p.y-h-c-cu)*no;pon(max(d,r-1.),.155,.040,24,d>r-1.?vec2(dp,-1.)*no:u,p);
 float s=mix(1.,-1.,step(.02,AB)*ss(.0,.4,AB));d=(p.y+h-c*s+cu)*no;pon(max(d,r-1.),.145,.040,25,d>r-1.?vec2(-dp*s,1.)*no:u,p);}
#define RAYO_PLACAS vec4 rayo(vec2 p){float z=alto(p),r=length(p);vec3 C=vec3(0);float A=0.;if(z>-5.){vec3 n=normalize(vec3(gG*(gM>=24?.9:1.),1.));Mat m=mat(vec3(p,z),n);float som=1.,ao=1.;for(int i=CERO;i<3;i++){float s=i==0?.05:i==1?.12:.24;float h=alto(p+SOL.xy*s)-(z+SOL.z*s*.75);som=min(som,1.-.85*ss(-.03,.05,h));if(h>-5.)ao=min(ao,1.-.45*ss(.0,.20,h+SOL.z*s*.75));}C=luzDe(m,n,ao,som);A=1.;}else if(r<1.){alto(p+vec2(-.05,.08));A=.55*ss(.16,-.02,gS);}vec4 g=luces(p,z>-5.?z:-9.);return vec4(C+g.rgb,max(A,sat(g.a)));}
float cepillado(vec2 p){float c=n3(vec3(p*vec2(4.,60.),1.))*.5+n3(vec3(p*vec2(60.,4.),3.))*.5;return mix(.5,c,ss(.012,.004,PX));}

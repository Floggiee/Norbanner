#ifndef PROPIO
#define PASA_DE_LARGO
float CERCA,TAPA;/* lo más cerca que pasó de algo el último rayo, y la sombra que dejó en la foto */
vec4 rayo(vec2 p){
#ifdef ANTES
 ANTES(p);
#endif
 float r=length(p);vec3 C=vec3(0);float A=0.;
 bool foto=r<1.;float z=ZMAX,fin=foto?0.:-ZMAX,d=1.;bool hit=false;
 CERCA=9.;for(int i=CERO;i<PASOS;i++){d=map(vec3(p,z));CERCA=min(CERCA,d);if(d<.0025){hit=true;break;}z-=d*FRENO;if(z<fin)break;}
 /* Una sola vuelta mide la superficie, lo que la tapa y su sombra; en la foto, la sombra que le cae. */
 vec3 q=vec3(p,hit?z:.06),n=vec3(0);float e0=max(.0022,PX*.25),ao=.35,som=1.,s=.05,sf=1.;
 if(hit||foto){int de=hit?0:16;for(int i=CERO+de;i<17;i++){vec3 k=vec3(0);float e=0.;
   if(i<4){k=.5773*(2.*vec3((((i+3)>>1)&1),((i>>1)&1),(i&1))-1.)*e0;}
   else if(i<6){if(i==4)n=normalize(n);e=.06+.10*float(i-4);k=n*e;}
   else if(i<16)k=SOL*s+n*.01;else k=vec3(-.05,.08,0);
   float h=map(q+k);
   if(i<4)n+=k*h;else if(i<6)ao+=h/e*.33;else if(i<16){som=min(som,sat(.5+.5*h/(.10*s+.01)));s+=clamp(h,.03,.14);if(s>.9)i=17;}else sf=h;if(hit&&i==15)break;}}
 if(hit){ao=sat(ao);som=som*som*(3.-2.*som);Mat m=mat(q,n);
  C=luzDe(m,n,ao,som);A=1.;}
 else if(foto)A=.55*ss(.16,-.02,sf);
 TAPA=A;vec4 g=luces(p,hit?z:-9.);C+=g.rgb;A=max(A,sat(g.a));
 return vec4(C,A);}
#endif
void main(){vec2 f=gl_FragCoord.xy-AT;vec4 s=vec4(0);prepara();
 for(int j=CERO;j<SS;j++)for(int i=CERO;i<SS;i++){vec2 p=((f+(vec2(i,j)+.5)/float(SS)-.5)/SIDE*2.-1.)*RANGO;
  vec4 c=rayo(p);c.rgb=c.rgb*(1.+c.rgb*.10)/(1.+c.rgb*.55);c.rgb=pow(max(c.rgb,0.),vec3(.4545));s+=vec4(min(c.rgb,1.),c.a);}
 s/=float(SS*SS);float a=max(s.a,max(s.r,max(s.g,s.b)));OUT=vec4(s.rgb,min(a,1.));}

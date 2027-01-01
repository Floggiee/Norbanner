/* mueve(d,n,m,toque): d segundos, n cuán cerca está el ratón (0-1), m dónde, toque si lo pulsan. */
const PERSONAJES=[
{id:'dragon',name:'Dragón mecánico',bg:'#1d1f26',what:'Una cabeza de acero con pistones: sus compuertas se cierran de golpe y vuelven a abrirse.',acerca:'Si acercas el ratón, abre del todo y te sigue con los ojos. Si lo tocas, muerde.',
 nace(){return{o:.9,u:0,prox:3.2,m:-1,x:0,y:0,r:0,h:0}},
 mueve(d,n,m,toque){const v=this.v;this.t+=d;v.u+=d;if(v.m<0&&(toque||v.u>v.prox&&n<.3)){v.m=0;v.u=0;v.prox=5+3*Math.abs(Math.sin(this.t*7.3))}
  let o=.90+.05*Math.sin(this.t*1.5)+.05*n,r=.25+.35*n;if(v.m>=0){v.m+=d;const u=v.m;o=u<.35?mix(o,1,paso(0,.35,u)):u<.50?1-paso(.35,.50,u):u<1.05?0:paso(1.05,1.75,u)*o;r=1;if(u>1.9)v.m=-1}
  v.o=o;v.r=suave(v.r,r,7,d);const s=this.t;v.x=suave(v.x,n>.3?m[0]:.45*Math.sin(s*.7)*Math.sin(s*.31),6,d);v.y=suave(v.y,n>.3?m[1]:.2*Math.sin(s*.5),6,d);
  v.h=v.m>1.05?Math.max(0,1-(v.m-1.05)/.85):suave(v.h,0,3,d);const b=this.t%3.7;this.K.set([v.o,Math.max(-1,Math.min(1,v.x)),Math.max(-1,Math.min(1,v.y)),v.r,b<.16?Math.sin(b/.16*Math.PI):0,v.h])}},
{id:'tibmec',name:'Tiburón mecánico',bg:'#0f2029',what:'Morro de acero y dos filas de dientes que giran como una sierra. De pronto, cierra la boca.',acerca:'Si acercas el ratón, la sierra acelera y te sigue con los ojos. Si lo tocas, muerde.',
 nace(){return{o:.9,u:0,prox:3.2,m:-1,x:0,y:0,r:0,h:0,g:0}},
 mueve(d,n,m,toque){const v=this.v;this.t+=d;v.u+=d;if(v.m<0&&(toque||v.u>v.prox&&n<.3)){v.m=0;v.u=0;v.prox=5+3*Math.abs(Math.sin(this.t*7.3))}
  let o=.90+.05*Math.sin(this.t*1.5)+.05*n,r=.25+.35*n;if(v.m>=0){v.m+=d;const u=v.m;o=u<.35?mix(o,1,paso(0,.35,u)):u<.50?1-paso(.35,.50,u):u<1.05?0:paso(1.05,1.75,u)*o;r=1;if(u>1.9)v.m=-1}
  v.o=o;v.r=suave(v.r,r,7,d);const s=this.t;v.x=suave(v.x,n>.3?m[0]:.45*Math.sin(s*.7)*Math.sin(s*.31),6,d);v.y=suave(v.y,n>.3?m[1]:.2*Math.sin(s*.5),6,d);
  v.h=v.m>1.05?Math.max(0,1-(v.m-1.05)/.85):suave(v.h,0,3,d);const b=this.t%3.7;v.g+=d*(.28+1.3*v.r*v.r);this.K.set([v.o,Math.max(-1,Math.min(1,v.x)),Math.max(-1,Math.min(1,v.y)),v.r,b<.16?Math.sin(b/.16*Math.PI):0,v.h,v.g])}},
{id:'garras',name:'Garras',bg:'#1e1210',what:'Una mano oxidada con cuchillas tamborilea sobre tu foto… y la rasga.',acerca:'Si acercas el ratón, la mano lo sigue. Si lo tocas, araña.',
 nace(){return{x:0,y:0,m:-1,u:0,prox:3.4,e:9,a:[0,0],b:[0,0],k:0,t:0}},
 mueve(d,n,m,toque){const v=this.v;this.t+=d;v.u+=d;v.t+=d;v.e+=d;let tx=.05*Math.sin(this.t*.6)+(n>.3?Math.max(-.35,Math.min(.35,m[0]*.45)):0),ty=.03*Math.sin(this.t*.9),ve=4;
  if(v.m<0&&(toque||v.u>v.prox)){v.m=0;v.u=0;v.prox=5+3*Math.abs(Math.sin(this.t*3.3));v.l=Math.sin(this.t*8)>0?1:-1}
  const q=[.0,.0,.0,.0];if(v.m>=0){v.m+=d;const w=v.m;if(w<.45){tx=.22*v.l;ty=.16;ve=9;q.fill(.8)}else if(w<.85){if(v.k===0){v.a=[v.x,v.y];v.b=[-.26*v.l,-.62];v.k=.001;v.e=0}const s=(w-.45)/.4;v.k=Math.max(.001,1-(1-s)**2.2);v.x=mix(v.a[0],v.b[0],v.k);v.y=mix(v.a[1],v.b[1],v.k);tx=v.x;ty=v.y;v.e=0}else{v.k=1;ve=3;q.fill(.9*(1-paso(1.5,1.9,w)));if(w>2.1){v.m=-1;v.k=0;v.fin=1}}}
  else{const c=v.t%2.6;for(let i=0;i<4;i++){const z=c-.9-(3-i)*.12;q[i]=z>0&&z<.24?Math.sin(z/.24*Math.PI)*.75:0}}
  v.x=suave(v.x,tx,ve,d);v.y=suave(v.y,ty,ve,d);v.q=(v.q||q).map((o,i)=>suave(o,q[i],26,d));this.K.set([v.x,v.y,...v.q,v.e,v.a[0],v.a[1],v.b[0],v.b[1],v.m<0?1:v.k])}},
{id:'acecho',name:'El acechador',bg:'#12161a',what:'Alguien se asoma por detrás de tu foto, te mira y se esconde. Cada vez trae otra máscara.',acerca:'Si acercas el ratón, se desliza hacia él sin dejar de mirarte. Si lo tocas, clava el cuchillo.',
 nace(){return{f:-.5,s:0,l:0,y:0,ma:0,modo:'fuera',u:0,e:9,k:0,kx:1.1,ky:-.5,ka:2.4,cx:0,cy:0,m:-1,n:0}},
 mueve(d,n,m,toque){const v=this.v;this.t+=d;v.u+=d;v.e+=d;let s=0,ve=1.5,la=.10*Math.sin(this.t*.5),gi=.15*Math.sin(this.t*.8);
  if(v.modo==='oculto'){ve=9;if(v.u>1.1&&v.s<.03||toque){v.modo='fuera';v.u=0;v.n++;v.ma=v.n%3;v.f=[-.5,.62,-1.15,.0,1.2,-.85][v.n%6]}}
  else{s=1;ve=v.u<1.5?2.2:6;la+=.34*paso(2.2,3.1,v.u)*(1-paso(4.6,5.2,v.u))*(v.n%2?1:-1);if(n>.3){const q=Math.atan2(m[0],m[1]);let da=Math.atan2(Math.sin(q-v.f),Math.cos(q-v.f));v.f+=Math.max(-.7,Math.min(.7,da*1.6))*d;v.f=Math.max(-1.5,Math.min(1.5,v.f));gi=Math.max(-.5,Math.min(.5,(m[0]-Math.sin(v.f))*.5));v.u=Math.min(v.u,3)}else if(v.u>6.2&&v.m<0){v.modo='oculto';v.u=0}}
  if(toque&&v.m<0){v.m=0;v.tx=Math.max(-.5,Math.min(.5,m[0]));v.ty=Math.max(-.5,Math.min(.5,m[1]))}if(v.m<0&&v.modo==='fuera'&&v.u>3.4&&v.u<3.45&&v.n%2===1){v.m=0;v.tx=.15*(v.f>0?-1:1);v.ty=-.1}
  const la_=v.f>0?-1:1;let kx=la_*1.28,ky=-.62,ka=la_>0?2.2:.95,kv=5,k=s*paso(1.2,2,v.u);if(v.m>=0){v.m+=d;k=1;const A=la_>0?2.55:.6;if(v.m<.38){kx=la_*1.25;ky=.15;ka=A+la_*.55;kv=10}else if(v.m<1.25){kx=v.tx-Math.cos(A)*.70;ky=v.ty-Math.sin(A)*.70;ka=A;kv=34;if(v.m>.47&&!v.ya){v.ya=true;v.e=0;v.cx=v.tx;v.cy=v.ty}}else{v.m=-1;v.ya=false}}
  v.s=suave(v.s,s,ve,d);v.l=suave(v.l,la-v.f*.35,3,d);v.y=suave(v.y,gi,3.5,d);v.k=suave(v.k,k,7,d);v.kx=suave(v.kx,kx*(1+.35*(1-v.k)),kv,d);v.ky=suave(v.ky,ky,kv,d);v.ka=suave(v.ka,ka,kv,d);
  this.K.set([v.f,v.s,-v.l,v.y,v.ma,v.ka,v.kx,v.ky,v.e,v.cx,v.cy,v.k>.04?v.k:0])}},
{id:'parca',name:'La Parca',bg:'#101614',what:'Abraza tu foto con dedos de hueso mientras suben las ánimas. Su guadaña da la vuelta al aro.',acerca:'Si acercas el ratón, te clava los ojos. Si lo tocas, un tajo.',
 nace(){return{x:0,y:0,g:-.72,b:-.72,m:-1,u:0,prox:4,w:0,o:.7}},
 mueve(d,n,m,toque){const v=this.v;this.t+=d;v.u+=d;const t=this.t;if(v.m<0&&(toque||v.u>v.prox)){v.m=0;v.u=0;v.prox=6+4*Math.abs(Math.sin(t*2.7))}
  let g=v.b+.04*Math.sin(t*.8);if(v.m>=0){v.m+=d;const q=v.m;g=q<.45?v.b+.38*paso(0,.45,q):v.b+.38-(Math.PI*2+.38)*paso(.45,1.45,q);if(q>1.5){v.m=-1;g=v.b}}
  let w=(g-v.g)/Math.max(d,.001);if(Math.abs(w)>40)w=0;v.w=suave(v.w,v.m>.45?Math.min(1,Math.abs(w)/6):0,14,d);v.g=g;
  v.x=suave(v.x,n>.3?Math.max(-1,Math.min(1,m[0])):.7*Math.sin(t*.5)*Math.sin(t*.19),4,d);v.y=suave(v.y,n>.3?Math.max(-1,Math.min(1,m[1]-1.2)):0,4,d);v.o=suave(v.o,n>.3||v.m>=0?1.5:.75+.2*Math.sin(t*1.7),5,d);
  const b=t%5.2;this.K.set([Math.sin(t*1.1),v.x,v.y,g,v.w,t,v.o,b<.22?Math.sin(b/.22*Math.PI):0])}},
{id:'sables',name:'Duelo de sables',bg:'#15151f',what:'Dos espadas de luz giran alrededor de tu foto y chocan delante con destellos y chispas.',acerca:'Si acercas el ratón, se ponen en guardia. Si lo tocas, empieza el duelo.',
 nace(){return{f:0,p:[{x:-1.2,y:0,a:1.5,w:0},{x:1.2,y:0,a:-1.5,w:0}],m:-1,u:0,prox:3,c:0,cx:0,cy:0,g:-1,l:1.6}},
 mueve(d,n,m,toque){const v=this.v;this.t+=d;v.u+=d;v.f+=d*(.95+.5*n);if(v.m<0&&(toque||v.u>v.prox)){v.m=0;v.g=-1;v.lado=Math.sin(this.t*9)>0?1:-1;v.prox=5+2*Math.abs(Math.sin(this.t*4.1))}
  /* golpes: momento, mano izquierda (x,y,rumbo) y derecha */
  const G=[[.42,-.96,-.86,.86,.96,-.86,2.28],[.98,-1.18,.72,-.42,1.14,-.60,2.45],[1.50,-.72,-1.06,1.14,1.15,.42,3.34],[2.08,-1.2,-.25,.42,1.2,-.25,2.72]];let obj,vel=5;
  if(v.m>=0){v.m+=d;const k=G.findIndex(g=>v.m<g[0]+.13);if(k<0){v.m=-1;v.u=0;obj=null}else{const g=G[k],pre=v.m<g[0]-.20;vel=pre?9:20;const e=pre?.75:0;obj=[[g[1],g[2],g[3]+e],[g[4],g[5],g[6]-e]];if(v.g<k&&v.m>=g[0]){v.g=k;v.c=1;const[a,b]=v.p,A=[Math.cos(a.a),Math.sin(a.a)],B=[Math.cos(b.a),Math.sin(b.a)],q=A[0]*B[1]-A[1]*B[0]||.01,s=((b.x-a.x)*B[1]-(b.y-a.y)*B[0])/q;v.cx=a.x+A[0]*Math.max(.2,Math.min(1.5,s));v.cy=a.y+A[1]*Math.max(.2,Math.min(1.5,s))}}}
  if(!obj){if(n>.35)obj=[[-1.0,-1.12,.50+.05*Math.sin(this.t*2)],[1.0,-1.12,Math.PI-.50+.05*Math.cos(this.t*2.3)]];else{const q=i=>{const f=v.f+i*Math.PI,R=1.27,h=.72;return[Math.sin(f)*R-Math.cos(f)*h,Math.cos(f)*R+Math.sin(f)*h,-f]};obj=[q(0),q(1)];vel=v.u<.8?5+v.u*8:14}}
  v.p.forEach((p,i)=>{const o=obj[i];p.x=suave(p.x,o[0],vel,d);p.y=suave(p.y,o[1],vel,d);let da=o[2]-p.a;da=Math.atan2(Math.sin(da),Math.cos(da));const s=da*(1-Math.exp(-vel*d));p.a+=s;p.w=suave(p.w,s/d,25,d)});
  v.c=Math.max(0,v.c-d*2.1);v.l=suave(v.l,v.m>=0?1.72:1.38,5,d);const[a,b]=v.p;this.K.set([a.x,a.y,a.a,b.x,b.y,b.a,v.c,v.cx,v.cy,a.w,b.w,v.l])}},
{id:'naves',name:'Batalla espacial',bg:'#0b0f1c',what:'Tu foto es una luna: cuatro cazas la rodean, pasan por detrás, se persiguen y disparan.',acerca:'Si acercas el ratón, aceleran. Si lo tocas, una ráfaga y una explosión.',
 nace(){return{a:[.9,0,2.2,1.1],s:-1,q:0,e:9,p:[0,0,0],u:0,prox:1.6,v:1,hit:false}},
 mueve(d,n,m,toque){const v=this.v;this.t+=d;v.u+=d;v.v=suave(v.v,1+.9*n,3,d);const w=[.95,.95,.80,.88];v.a=v.a.map((a,i)=>a+w[i]*v.v*d);v.a[1]=v.a[0]-.92-.10*Math.sin(this.t*.7);
  if(v.s<0&&(toque||v.u>v.prox)){v.s=0;v.u=0;v.q=Math.sin(this.t*5)>0||toque?0:1;v.hit=toque||Math.sin(this.t*2.3)>.1;v.ya=false;v.prox=1.3+1.6*Math.abs(Math.sin(this.t*3.3))}
  if(v.s>=0){v.s+=d*.95;if(v.hit&&!v.ya&&v.s>.62){v.ya=true;v.e=0;const i=v.q?3:1,a=v.a[i]+1.02+.35,B=i===3?[[.98,-.18,0],[-.06,-.34,-.94],1.3]:[[.94,.34,0],[.10,-.28,.95],1.42];const N=u=>{const l=Math.hypot(...u);return u.map(x=>x/l)},U=N(B[0]),V=N(B[1]);v.p=[0,1,2].map(k=>(U[k]*Math.cos(a)+V[k]*Math.sin(a))*B[2])}if(v.s>1)v.s=-1}
  v.e+=d;this.K.set([...v.a,v.s,v.e,...v.p,v.v-1,v.q])}},
{id:'tormenta',name:'Tormenta',bg:'#12122a',what:'Un aro de bobinas de cobre: los rayos saltan de borne en borne y cruzan por delante de tu foto.',acerca:'Si acercas el ratón, los rayos lo persiguen. Si lo tocas, una descarga.',
 nace(){return{n:0,x:0,y:0,d:0,g:0,a:0,b:3,f:0,u:0,prox:1}},
 mueve(d,n,m,toque){const v=this.v;this.t+=d;v.u+=d;v.g+=d*.16;v.n=n;v.x=suave(v.x,m[0],18,d);v.y=suave(v.y,m[1],18,d);if(toque)v.d=1;v.d=Math.max(0,v.d-d*1.25);
  if(v.u>v.prox&&n<.3){v.u=0;v.f=1;v.a=Math.floor(Math.abs(Math.sin(this.t*12.9))*5.99);v.b=(v.a+2+Math.floor(Math.abs(Math.sin(this.t*7.7))*2.99))%6;v.prox=.7+1.7*Math.abs(Math.sin(this.t*3.7))}v.f=Math.max(0,v.f-d*2.3);
  this.K.set([v.n,v.x,v.y,v.d,v.g,v.a,v.b,v.f>.1?.4+.6*v.f:0])}},
{id:'jade',name:'Dragón de jade',bg:'#10231c',what:'Se enrosca alrededor de tu foto: pasa por delante, por detrás y echa fuego.',acerca:'Si acercas el ratón, se detiene y te mira. Si lo tocas, echa fuego.',
 nace(){return{f:.9,w:0,vel:.42,y:.35,b:0,fu:0,m:-1,u:0,prox:5}},
 mueve(d,n,m,toque){const v=this.v;this.t+=d;v.u+=d;if(v.m<0&&(toque||v.u>v.prox)){v.m=0;v.u=0;v.prox=7+4*Math.abs(Math.sin(this.t*3.1))}
  let ab=.10+.08*Math.sin(this.t*1.9),fu=0;if(v.m>=0){v.m+=d;ab=paso(0,.3,v.m)*(1-paso(1.7,2,v.m));fu=paso(.28,.5,v.m)*(1-paso(1.5,1.8,v.m));if(v.m>2)v.m=-1}
  v.vel=suave(v.vel,(v.m>=0?.22:.42)*(1-.9*n),4,d);v.f+=v.vel*d;v.w+=v.vel*d*3.2+d*.55;v.b=suave(v.b,ab,12,d);v.fu=fu;v.y=suave(v.y,n>.35&&v.m<0?1.15:.38,5,d);
  const b=this.t%4.1;this.K.set([v.f%(Math.PI*2),v.w,v.b,v.fu,v.y,b<.16?Math.sin(b/.16*Math.PI):0])}},
{id:'gato',name:'Gato',bg:'#2a2320',what:'Pasea por el borde, se sienta a mirar y salta por delante de tu foto.',acerca:'Si acercas el ratón, se sienta y te mira. Si lo tocas, salta.',
 nace(){return{f:1.4,g:0,modo:'anda',u:0,s:0,a:0,w:1,y:0,h:0,pp:0,q:0,prox:0}},
 mueve(d,n,m,toque){const v=this.v;this.t+=d;v.u+=d;const R=1.085,DP=Math.PI*2;const pos=f=>[Math.sin(f)*R,Math.cos(f)*R];
  const fn=((v.f%DP)+DP)%DP;let an=0,si=0,ai=0,ag=0,mira=0,alto=0;
  const salta=b=>{v.modo='salta';v.u=0;v.de=v.f;v.a_=b};
  if(v.modo==='anda'){an=1;const cerca=n>.4;if(cerca&&v.u>.3){v.modo='mira';v.u=0}else if(toque)salta(v.f+2.3);
   else{const vel=.52*v.w;v.f+=vel*d;v.g-=vel*d*R*14.7;if(v.prox===0&&fn>6.1){v.modo='sienta';v.u=0;v.prox=1}else if(v.prox===1&&fn>4.95&&fn<5.2){salta(v.f+2.45);v.prox=0}else if(v.prox===1&&fn>1&&fn<2)v.prox=1}}
  else if(v.modo==='sienta'||v.modo==='mira'){si=1;const e=v.modo==='mira';mira=e?1:paso(.8,1.3,v.u)*(1-paso(3.6,4.1,v.u));if(toque)salta(v.f+2.3);else if(e?n<.15&&v.u>1:v.u>5){v.modo='anda';v.u=0}}
  else{const L=1.15;ag=v.u<.28?1:v.u>.92?1:0;const u=Math.min(1,Math.max(0,(v.u-.26)/.66));ai=Math.max(0,Math.sin(Math.PI*u))**.6;v.f=mix(v.de,v.a_,u*u*(3-2*u)*.5+u*.5);v.salto=u;if(v.u>L){v.f=v.a_;v.modo='anda';v.u=0;v.salto=0}}
  v.w=suave(v.w,an,9,d);v.s=suave(v.s,si,5.5,d);v.a=v.modo==='salta'?ai:suave(v.a,0,16,d);v.q=suave(v.q,ag,14,d);
  const haciaX=(m[0]-Math.sin(v.f)*1.3),giro=mira*(v.modo==='mira'?1.35-.35*Math.max(-1,Math.min(1,haciaX*Math.cos(v.f))):1.25);v.y=suave(v.y,giro,6,d);v.h=suave(v.h,mira*.5,5,d);
  let p=pos(v.f);if(v.modo==='salta'){const A=pos(v.de),B=pos(v.a_),u=v.salto,C=[(A[0]+B[0])*.5*1.0,(A[1]+B[1])*.5+ (Math.abs(A[1]+B[1])<.2?.5:.55)*Math.sign(A[1]+B[1]||1)],i=1-u;p=[i*i*A[0]+2*i*u*C[0]+u*u*B[0],i*i*A[1]+2*i*u*C[1]+u*u*B[1]]}
  const b=this.t%4.3;this.K.set([p[0],p[1],-v.f,v.g,v.s,v.a,-v.y,v.h,0,b<.14?Math.sin(b/.14*Math.PI):0,v.q,v.w])}},
{id:'koi',name:'Peces koi',bg:'#0e2230',what:'Dos koi nadan en círculo sobre tu foto como en un estanque.',acerca:'Si acercas el ratón, nadan hacia él como si trajeras comida. Si lo tocas, salen disparados.',
 nace(){return{p:[{x:1.15,y:0,a:-Math.PI/2,f:0,c:0,v:.5},{x:-1.15,y:0,a:Math.PI/2,f:2,c:0,v:.5}],s:0,o:9,ox:0,oy:0}},
 mueve(d,n,m,toque){const v=this.v;this.t+=d;if(toque){v.s=1;v.o=0;v.ox=m[0];v.oy=m[1]}v.s=Math.max(0,v.s-d*.9);v.o+=d;
  v.p.forEach((p,i)=>{const q=v.p[1-i];let an=Math.atan2(p.x,p.y)+.55,R=1.17+.10*Math.sin(this.t*.37+i*2);let tx=Math.sin(an)*R,ty=Math.cos(an)*R;
   if(n>.3&&v.s<.2){const g=this.t*.9+i*Math.PI;tx=m[0]+Math.cos(g)*.34;ty=m[1]+Math.sin(g)*.34}
   if(v.s>.2){tx=p.x+(p.x-v.ox)*3;ty=p.y+(p.y-v.oy)*3}
   const dx=p.x-q.x,dy=p.y-q.y,l=Math.hypot(dx,dy);if(l<.55){tx+=dx/l*(.55-l)*1.6;ty+=dy/l*(.55-l)*1.6}
   const rr=Math.hypot(p.x,p.y);if(rr>1.36){tx=p.x*.5-p.y*-.9;ty=p.y*.5-p.x*.9}
   let da=Math.atan2(ty-p.y,tx-p.x)-p.a;da=Math.atan2(Math.sin(da),Math.cos(da));const gi=Math.max(-2.6,Math.min(2.6,da*3.2));
   const di=Math.hypot(tx-p.x,ty-p.y),ve=v.s>.2?1.5:n>.3?Math.min(.75,.22+di*.8):.50;p.v=suave(p.v,ve,3,d);p.a+=gi*d;p.c=suave(p.c,gi,5,d);p.x+=Math.cos(p.a)*p.v*d;p.y+=Math.sin(p.a)*p.v*d;p.f+=d*(3.2+p.v*7)});
  const[a,b]=v.p;this.K.set([a.x,a.y,a.a,a.f,a.c*.28,b.x,b.y,b.a,b.f,b.c*.28,v.o,v.ox,v.oy])}},
{id:'pulpo',name:'Pulpo',bg:'#241433',what:'Se asoma por detrás y abraza tu foto con los tentáculos.',acerca:'Si acercas el ratón, te sigue con los ojos y aparta los tentáculos. Si lo tocas, aprieta.',
 nace(){return{a:0,x:0,y:0,g:0,s:0}},
 mueve(d,n,m,toque){const v=this.v;this.t+=d;if(toque)v.s=1;v.s=Math.max(0,v.s-d*.8);const t=this.t;v.a=suave(v.a,n>.3?1:0,3.5,d);v.g=suave(v.g,v.s>.15?1:.0,9,d);
  v.x=suave(v.x,n>.3?Math.max(-1,Math.min(1,m[0])):.8*Math.sin(t*.6)*Math.sin(t*.23),6,d);v.y=suave(v.y,n>.3?Math.max(-1,Math.min(1,m[1]-1.2)):-.3+.3*Math.sin(t*.43),6,d);
  const b=t%4.6;this.K.set([v.a,v.g,v.x,v.y,b<.2?Math.sin(b/.2*Math.PI):0,Math.sin(t*.9)])}},
{id:'tiburon',name:'Tiburón',bg:'#0d1e2b',what:'Da vueltas a tu foto y, cuando menos lo esperas, salta por encima con la boca abierta.',acerca:'Si acercas el ratón, nada más rápido, en guardia. Si lo tocas, ataca.',
 nace(){return{f:.6,g:0,u:0,prox:5,modo:'nada',vel:.6,b:0,sal:0,i:0,o:9}},
 mueve(d,n,m,toque){const v=this.v;this.t+=d;v.u+=d;v.o+=d;const R=1.25;let x,y,a,b=0;
  if(v.modo==='nada'){v.vel=suave(v.vel,n>.3?1.25:.62,3,d);v.f+=v.vel*d;v.g+=d*(3+v.vel*6);if(toque||v.u>v.prox&&n<.3){v.modo='salta';v.u=0;v.prox=6+4*Math.abs(Math.sin(this.t*5.7));v.de=v.f;v.a_=v.f+2.75}
   x=Math.sin(v.f)*R;y=Math.cos(v.f)*R;a=-v.f}
  if(v.modo==='salta'){const L=1.35,u=Math.min(1,v.u/L),A=[Math.sin(v.de)*R,Math.cos(v.de)*R],B=[Math.sin(v.a_)*R,Math.cos(v.a_)*R],T=.42,p1=[A[0]+Math.cos(v.de)*T,A[1]-Math.sin(v.de)*T],p2=[B[0]-Math.cos(v.a_)*T,B[1]+Math.sin(v.a_)*T],i=1-u;
   const c=k=>i*i*i*A[k]+3*i*i*u*p1[k]+3*i*u*u*p2[k]+u*u*u*B[k],e=k=>3*i*i*(p1[k]-A[k])+6*i*u*(p2[k]-p1[k])+3*u*u*(B[k]-p2[k]);x=c(0);y=c(1);a=Math.atan2(e(1),e(0));b=paso(.08,.34,u)*(1-paso(.60,.72,u));v.sal=Math.sin(Math.PI*u);v.g+=d*9;if(u>=1){v.f=v.a_;v.modo='nada';v.u=0;v.o=0;v.sal=0}}
  this.K.set([x,y,a,v.g,b,v.sal,v.f%(Math.PI*2),v.o,v.modo==='nada'?v.vel*.35:-.0])}},
];
const vida=f=>{f.K=new Float32Array(16);f.m=[0,0];f.t=3;f.v=f.nace();for(let i=0;i<110;i++)f.mueve(.016,0,[0,0],false);return f};

void frame(float2 p) {
    float R=1.105,N=PX>.02?30.:44.;
    over(float3(.05,.053,.06),ed(R,.078));
    float k=a/TAU*N+T*.12,id=mod(floor(k),N);
    float2 q=float2((frac(k)-.5)*TAU/N*R,r-R)/.066;
    float l=length(q);
    float th=atan2(q.y,q.x)/TAU*8.+h1(id)*8.,s=floor(th);
    float z=step(.46,l),hh=h1(mod(s,8.)+z*11.+id*5.);
    float3 n=normalize(float3(float2(cos((s+.5)/8.*TAU),sin((s+.5)/8.*TAU))*.75*z,1.));
    float3 c=float3(.10,.115,.14)+env(normalize(float3((float2(hh,h1(hh*77.))-.5)*2.2+n.xy*.5,.6)))*.55+float3(.35,.38,.42)*(1.-z);
    float tw=pow(sat(.5+.5*sin(T*1.5+h1(id+3.)*TAU+hh*1.6)),12.);
    c+=lerp(((float3)(1.8)),1.2+1.2*cos(TAU*(hh+float3(0,.33,.67))),.35)*tw*1.4;
    c*=ss(1.05,.75,l)*.55+.45;
    over(c,sat((1.-l)*.066/PX+.5));
    float g=pow(sat(.5+.5*sin(T*1.5+h1(id+3.)*TAU)),40.);
    glow(float3(1.2,1.25,1.4)*g*(.05/(abs(q.x)+.06)*exp(-abs(q.y)*2.6)+.05/(abs(q.y)+.06)*exp(-abs(q.x)*2.6))*.6);
    hilo(1.186,.010,float3(.92,.93,.96));
    hilo(1.024,.010,float3(.92,.93,.96));
}

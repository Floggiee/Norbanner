void frame(float2 p) {
    float R=1.112,w=.074,x=(r-R)/w;
    const float N=88.;
    float2 g=float2(a/TAU*N,(r-R)/(TAU*R/N)+.5);
    float2 i=floor(g),f=frac(g)-.5;
    float t=mod(i.x+i.y,2.)<1.?1.:0.;
    float b=t>.5?cos(f.x*2.4):cos(f.y*2.4);
    float li=t>.5?abanico(T*.3):abanico(T*.3+1.57);
    float3 c=float3(.040,.041,.046)*(.45+.75*li)*(.35+.85*b);
    c+=((float3)(.30))*pow(abs(cos(a-1.9-T*.12)),40.)*ss(.9,.1,abs(x-.2))*.35;
    over(c,ed(R,w));
    hilo(1.191,.009,float3(.42,.43,.46));
    float s=mod(a+T*.9,TAU)/TAU;
    float3 rd=float3(1.5,.020,.028)*(.30+1.7*pow(s,5.));
    float d=abs(r-1.026);
    over(rd,sat((.010-d)/PX+.5));
    glow(rd*.0018/(d+.012)*ss(.12,.0,d)*step(1.,r+.03));
}

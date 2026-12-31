void frame(float2 p) {
    float R=1.105,w=.078,x;
    float3 n=tor(R,w,x);
    float ph=n.y*.55+a/TAU*2.+.35*fb3(float3(u*2.2,T*.1))+T*.05;
    float3 ir=.5+.5*cos(TAU*(ph+float3(0,.30,.62)));
    float3 al=lerp(float3(.80,.77,.76),ir,.20);
    float df=sat(dot(n,normalize(float3(-.4,.75,.65))));
    float3 c=al*(.20+.72*df)+ir*pow(1.-n.z,2.)*.28+env(refl(n))*.10;
    over(c,ed(R,w));
}

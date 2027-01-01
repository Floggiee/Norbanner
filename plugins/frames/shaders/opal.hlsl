void frame(float2 p) {
    float R=1.108,w=.078,x;
    float3 n=tor(R,w,x);
    float2 v=rt(T*.03,u)*r;
    float o=fb3(float3(v*2.2,T*.07)),q=fb3(float3(v*2.6+o*1.2,5.-T*.06));
    float3 fl=.5+.5*cos(TAU*(q*1.9+o*.7+T*.06+float3(0,.33,.67)));
    fl=pow(fl,((float3)(1.7)));
    float on=ss(.40,.62,fb3(float3(v*2.4-o*1.2,9.+T*.10)));
    float3 c=lerp(float3(.24,.32,.38),lerp(((float3)(dot(fl,((float3)(.33))))),fl,.62)*float3(.72,.82,.98),.12+.60*on);
    c*=.22+.70*sat(dot(n,normalize(float3(-.4,.75,.65))));
    over(c+env(refl(n))*(.04+.35*pow(1.-n.z,3.)),ed(R,w));
    vidrio(R,w,.35);
}

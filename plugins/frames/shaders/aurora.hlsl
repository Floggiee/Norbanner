void frame(float2 p) {
    float R=1.105,w=.075,x;
    tor(R,w,x);
    float e=ed(R,w);
    float k=.5+.5*sin(a+T*.35+.5*sin(a*2.-T*.22)),m=.5+.5*sin(a*2.-T*.27+1.3+.4*sin(a+T*.3));
    float3 c=lerp(float3(.004,.42,.20),float3(.01,.16,.55),k);
    c=lerp(c,float3(.30,.03,.58),m*m*.75);
    float v=fb3(float3(rt(T*.12,u)*2.6,T*.14+x*.25));
    c*=.30+1.25*ss(.30,.70,v);
    c*=.55+.6*(1.-x*x);
    over(c,e);
    glow(c*.16*exp(-abs(r-R)*13.)*(1.-e));
    vidrio(R,w,.45);
}

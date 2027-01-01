void frame(float2 p) {
    float R=1.108,w=.082,x;
    float3 n=tor(R,w,x);
    float3 f=float3(1.02,.60,.19);
    float3 c=env(refl(n))*f*.42+f*f*.10;
    c+=f*.35*pow(abs(cos(a-T*.35)),36.)*(1.-x*x);
    over(c,ed(R,w));
    const float N=30.;
    float gx=a/TAU*N,i=mod(floor(gx),N);
    float2 q=float2(frac(gx)-.5,x*.58);
    float h=h1(i),k=h1(i+40.),m=h1(i+80.);
    float d=seg(q,float2(-.22,-.34),float2(-.22,.34));
    d=min(d,seg(q,float2(-.22,h>.5?.34:.05),float2(.24,h>.5?.08:.34)));
    d=min(d,k>.4?seg(q,float2(-.22,-.05),float2(.24,m>.5?-.32:.10)):seg(q,float2(.24,-.34),float2(.24,.10)));
    float s=mod(a+T*.6,TAU)/TAU;
    float b=.12+1.3*pow(s,1.8);
    float on=lerp(ss(.115,.055,d),.45*ss(.7,.3,abs(x)),ss(.012,.024,PX))*ed(R,w);
    over(float3(.040,.010,.002),on*.92);
    over(float3(1.9,.30,.012)+float3(.0,.55,.12)*s*s,on*sat(b));
    glow(float3(1.7,.13,.002)*b*.22*exp(-d*6.)*ed(R,w));
}

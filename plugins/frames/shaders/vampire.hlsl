void frame(float2 p) {
    float R=1.11,w=.072,x;
    float3 n=tor(R,w,x);
    float t=frac(T*.55);
    float lat=exp(-t*9.)+.6*exp(-pow((t-.24)*16.,2.));
    float2 v=rt(T*.10,u);
    float o=fb3(float3(v*2.,T*.12)),m=fb3(float3(v*4.+o*2.,x*.3+T*.1));
    float3 c=lerp(float3(.022,.0,.003),float3(.36,.003,.012),ss(.32,.70,m));
    c*=.65+.8*lat;
    c*=.35+.8*(1.-x*x);
    c+=env(refl(n))*float3(.5,.10,.11)*.38;
    over(c,ed(R,w));
    glow(float3(.9,.01,.03)*(.05+.12*lat)*exp(-abs(r-R)*11.)*(1.-ed(R,w))*step(1.,r));
    vidrio(R,w,.75);
    filo(1.189,.012,float3(.88,.88,.92));
    filo(1.028,.012,float3(.88,.88,.92));
}

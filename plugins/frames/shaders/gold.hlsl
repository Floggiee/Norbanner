void frame(float2 p) {
    float x;
    float3 n=tor(1.085,.062,x);
    float3 f=float3(1.05,.66,.24);
    float3 c=env(refl(n))*f*1.15+f*f*.12;
    c+=f*.55*pow(abs(cos(a-T*.4)),40.)*(1.-x*x);
    over(c,ed(1.085,.062));
    hilo(1.196,.012,f);
}

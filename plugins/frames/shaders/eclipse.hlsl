void frame(float2 p) {
    float d=max(r-1.,0.),o=ss(1.-PX,1.+PX,r);
    float n=fbm(float3(u*3.,T*.06)),m=fbm(float3(u*13.,r*1.3-T*.04));
    glow(float3(1.15,1.02,.86)*(.030/(d+.030))*exp(-d*7.5)*(.45+.55*n+.65*m)*o*.95);
    glow(float3(1.6,1.3,1.05)*sat((fi(.008)-abs(r-1.008-PX*.3))/PX+.5));
    float b=.8-T*.22;
    float2 q=p-float2(cos(b),sin(b))*1.008;
    float l=length(q);
    glow(float3(1.6,1.45,1.25)*(.0022/(l*l+.0022)+.007/(l+.03))*ss(.36,.0,l)*.8);
}

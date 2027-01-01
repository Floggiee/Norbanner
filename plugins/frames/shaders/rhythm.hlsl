void frame(float2 p) {
    float N=PX>.02?44.:80.;
    float g=a/TAU*N,i=mod(floor(g),N);
    float q=abs(frac(g)-.5)*TAU/N*r;
    float s=min(i,N-i)/N*2.;
    float bt=pow(.5+.5*cos(frac(T*1.6)*PI),3.);
    float h=.12+.55*pow(n3(float3(s*9.,T*3.2,2.)),1.3)+.35*n3(float3(i*.9,T*5.,7.))+bt*.35*ss(.5,.0,s);
    h=sat(h);
    float y=(r-1.035)/.175;
    float3 c=lerp(float3(.02,.55,1.2),float3(.75,.05,1.1),ss(.0,.55,s));
    c=lerp(c,float3(1.4,.10,.35),ss(.5,1.,s));
    float hw=TAU/N*r*.5-max(.012,PX*.5);
    float m=sat((hw-q)/PX+.5)*sat((r-1.035)/PX+.5);
    over(c*.09+.006,m*sat((1.-y)*.175/PX+.5)*.75);
    over(c*(.55+.8*y)+((float3)(.35))*ss(h-.18,h,y),m*sat((h-y)*.175/PX+.5));
    float d=abs(r-1.017);
    over(c*(.6+.7*bt)+.15,sat((fi(.007)-d)/PX+.5));
    glow(c*(.10+.25*bt)*exp(-max(r-1.02,0.)*16.)*step(1.,r));
}

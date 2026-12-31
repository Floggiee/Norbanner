void frame(float2 p) {
    float R=1.11,w=.086,x=(r-R)/w,e=ed(R,w);
    float N=PX>.02?44.:66.;
    float cw=TAU*R/N;
    float2 q=float2(a/TAU*N,(r-R)/cw);
    float2 s=float2(1.,1.7320508);
    float2 A1=q-s*floor(q/s+.5),B1=q-s*.5-s*floor((q-s*.5)/s+.5);
    float2 g=dot(A1,A1)<dot(B1,B1)?A1:B1;
    float2 id=q-g;
    id.x=mod(id.x+.01,N);
    float2 ag=abs(g);
    float hx=max(ag.x,dot(ag,float2(.5,.8660254)));
    float ln=ss(.5-max(.10,PX/cw*1.2),.5,hx);
    float b=0.;
    for(int k=0;k<2;k++) {
        float tt=T*.55+float(k)*.5,n=floor(tt),f=frac(tt);
        float d=abs(dan(a,h1(n+float(k)*37.)*TAU));
        b+=exp(-pow((d-f*3.2)*4.,2.))*(1.-f)*1.5+exp(-d*d*14.)*exp(-f*7.)*2.;
    }
    float tw=.5+.5*sin(T*1.2+h2(floor(id*2.+.5))*TAU);
    over(float3(.004,.035,.060),e*.80);
    float3 c=lerp(float3(.02,.42,.75),float3(.45,1.2,1.5),sat(b*.6));
    glow(c*(ln*(.28+b)+(1.-ln)*(.05*tw+b*.28))*e);
    float d=abs(abs(r-R)-w);
    over(float3(.18,.75,1.1)*(.55+b*.6),sat((fi(.007)-d)/PX+.5)*.9);
    glow(float3(.02,.4,.8)*.06*exp(-d*22.)*(1.-e)*step(1.,r));
}

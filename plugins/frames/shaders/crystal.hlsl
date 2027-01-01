void frame(float2 p) {
    float R=1.105,w=.085,x;
    float3 n=tor(R,w,x);
    float e=ed(R,w);
    over(float3(.10,.22,.34),e*.42);
    float g=T*.4;
    for(int k=0;k<3;k++) {
        float o=float(k)*.09-.09;
        float3 q=float3(k==0,k==1,k==2);
        float c1=pow(sat(dot(u,float2(sin(g),-cos(g)))),3.),c2=pow(sat(dot(u,float2(-sin(g),cos(g)))),5.);
        glow(q*(ss(.24,.0,abs(x+.45+o))*c1*1.1+ss(.18,.0,abs(x-.50-o))*c2*.6)*e);
    }
    float3 c=env(refl(n));
    glow(c*(.05+.9*pow(1.-n.z,2.))*e*.8);
    float s=dan(a,-T*.8);
    glow(float3(.8,.95,1.1)*exp(-s*s*7.)*ss(1.,.1,abs(x))*.45*e);
    vidrio(R,w,1.);
}

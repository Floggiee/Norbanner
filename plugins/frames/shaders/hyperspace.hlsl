void frame(float2 p) {
    float R=1.115,w=.092,e=ed(R,w);
    float z=(r-1.02)/.19;
    over(lerp(float3(.004,.010,.05),float3(.02,.09,.32),pow(sat(1.-z),2.)),e*.96);
    float pul=.6+.4*sin(T*.8);
    for(int k=0;k<3;k++) {
        float f=float(k),N=PX>.02?40.+f*8.:78.+f*31.;
        float g=a/TAU*N+f*.37,i=mod(floor(g),N),q=abs(frac(g)-.5)*TAU/N*r;
        float t=frac(T*(.45+.35*h1(i+f*90.))+h1(i*3.+f*17.));
        float hd=t*1.35,ln=.12+.65*t*(.6+.6*pul);
        float b=ss(hd-ln,hd,z)*step(z,hd);
        float ww=max(.0035+.004*t,PX*.55);
        glow(lerp(float3(.18,.42,1.4),float3(1.2,1.35,1.6),b*b)*b*sat((ww-q)/PX+.5)*e*(.45+.8*h1(i+f*5.)));
    }
    float d=abs(r-1.022);
    glow(float3(.25,.6,1.5)*.0018/(d+.010)*ss(.1,.0,d)*e);
    filo(1.206,.006,float3(.35,.45,.65));
}

void frame(float2 p) {
    float R=1.11,w=.086,x;
    tor(R,w,x);
    float e=ed(R,w);
    over(float3(.010,.007,.030),e*.95);
    for(int i=0;i<3;i++) {
        float f=float(i);
        float2 v=rt(T*(.22+.12*f)*(mod(f,2.)<.5?1.:-1.),u);
        float y=(fbm(float3(v*3.2,T*.7+f*7.))-.47)*2.5;
        float d=abs(x-y);
        float b=.12+1.25*ss(.35,.72,n3(float3(v*1.8,T*.9+f*3.)));
        float3 c=lerp(float3(.10,.16,1.3),float3(.65,.08,1.3),f/2.);
        glow((c*.022/(d+.05)+float3(.9,.85,1.2)*ss(.085,.0,d))*b*e*ss(1.,.72,abs(x)));
    }
    glow(float3(.22,.12,.9)*.07*exp(-abs(r-R)*12.)*(1.-e));
    vidrio(R,w,.7);
}

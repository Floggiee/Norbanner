void frame(float2 p) {
    float R=1.108,w=.076;
    over(float3(.010,.010,.013)+((float3)(.06))*abanico(T*.12),ed(R,w));
    float t=T*.32,f=frac(t);
    float rv=.22+.76*(f<.9?1.-pow(1.-f/.9,1.8):1.-ss(.9,1.,f)*.98);
    rv+=.012*sin(T*38.)*step(.8,rv);
    float k=mod(-a-PI*.5+TAU-.55,TAU)/(TAU-1.1);
    float N=PX>.02?40.:64.;
    if(k<=1.) {
        float i=floor(k*N),q=(frac(k*N)-.5)*(TAU-1.1)/N*r;
        float hw=(TAU-1.1)/N*r*.5-max(.013,PX*.5);
        float z=(i+.5)/N;
        float3 c=lerp(float3(.75,.80,.88),float3(1.4,.42,.02),ss(.45,.72,z));
        c=lerp(c,float3(1.6,.03,.02),ss(.78,.82,z));
        float on=step(z,rv);
        float m=sat((hw-abs(q))/PX+.5)*sat((.046-abs(r-R))/PX+.5);
        float hd=exp(-(rv-z)*22.)*on;
        over(lerp(c*.055,c*(.75+.9*hd),on),m);
        glow(c*on*(.05+.16*hd)*ed(R,w));
    }
    else {
        float m=mod(floor(t),5.);
        float q=(k-1.)*(TAU-1.1)*R/ (1.1*R);
        float g=(1.-q)*7.-1.;
        float i=floor(g);
        if(i>=0.&&i<5.) {
            float hh=length(float2((frac(g)-.5)*1.1/7.*R,r-R));
            float s=max(.026,PX*1.1);
            over(i<=m?float3(.05,1.0,.45):float3(.03,.06,.045),sat((s-hh)/PX+.5));
        }
    }
    filo(1.190,.011,float3(.72,.74,.78));
    filo(1.026,.009,float3(.72,.74,.78));
}

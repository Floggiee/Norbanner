void frame(float2 p) {
    float R=1.110,w=.086,e=ed(R,w);
    float y=(r-R)/w;
    float g=a+T*.42;
    float wv=.42*sin(g*7.+.9*sin(g*3.-T*.5))+.18*sin(g*12.-T*.8);
    float z=y-wv*.75;
    float3 c=lerp(float3(.006,.035,.17),float3(.015,.17,.46),ss(-1.2,.6,z));
    float ln=PX>.02?2.6:4.2;
    float st=abs(frac(z*ln*.5+.12*sin(g*5.))-.5)*2.;
    float aw=PX/w*ln*1.0;
    c=lerp(c,float3(.16,.50,.78),ss(.30+aw,.30-aw,st)*.85*ss(1.,-.4,z));
    float cr=z-.42;
    float fo=.09*abs(sin(g*15.+1.2*sin(g*7.)))-.04;
    fo*=ss(.024,.010,PX);
    float m=sat((cr+fo)*w/PX+.5);
    float3 bg=float3(.010,.020,.050);
    c=lerp(c,bg,m);
    float ed2=abs(cr+fo);
    c=lerp(c,float3(.92,.96,1.),sat((max(.13,PX/w*.55)-ed2)*w/PX+.5));
    over(c,e*.98);
    float N=60.,q=g/TAU*N,i=mod(floor(q),N);
    float d=length(float2((frac(q)-.5)*TAU/N*R,r-R-w*(.55+.35*h1(i))));
    over(float3(.9,.95,1.),sat((max(.007,PX*.5)*(.5+h1(i+4.))-d)/PX+.5)*step(.5,h1(i+9.))*m*e);
    filo(1.200,.009,float3(.80,.72,.52));
    filo(1.022,.009,float3(.80,.72,.52));
}

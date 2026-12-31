void frame(float2 p) {
    float R=1.110,w=.086,e=ed(R,w);
    float y=(r-R)/w;
    over(lerp(float3(.060,.012,.040),float3(.16,.035,.085),.5+.5*sin(a+T*.2))*(.6+.4*(1.-y*y)),e*.90);
    for(int k=0;k<3;k++) {
        float f=float(k),N=PX>.02?12.+f*3.:18.+f*5.;
        float g=(a+T*(.13+.06*f))/TAU*N+f*.4,i=mod(floor(g),N);
        float h=h1(i+f*30.),z=h1(i*2.+f*13.+5.);
        float2 q=float2((frac(g)-.5-(h-.5)*.35)*TAU/N*R,(r-R)-w*.48*sin(T*(.5+.4*z)+h*TAU));
        q=rt(T*(.6+z)*(h>.5?1.:-1.)+h*TAU,q);
        float s=(PX>.02?.060:.047)*(.75+.4*z);
        q/=s;
        float fl=.55+.45*abs(cos(T*(.8+h)+z*6.));
        q.y/=fl;
        float wd=.52*sqrt(sat(1.-q.x*q.x))*(1.-.25*q.x);
        float nt=.22-abs(q.y)*1.1;
        float d=max(abs(q.y)-wd,q.x-1.+max(nt,0.)*1.4);
        float m=sat(-d*s*fl/PX+.5)*step(abs(q.x),1.05);
        float3 c=lerp(float3(.95,.24,.42),float3(1.05,.66,.74),ss(-.8,.9,q.x));
        c*=.72+.35*fl+.12*ss(.08,.0,abs(q.y));
        over(c*(.62+.19*f),m*ss(1.05,.85,abs(y)));
    }
    filo(1.200,.008,float3(.95,.55,.62));
    filo(1.022,.008,float3(.95,.55,.62));
}

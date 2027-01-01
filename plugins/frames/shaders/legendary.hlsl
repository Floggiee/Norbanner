void frame(float2 p) {
    float R=1.108,w=.066,x;
    float3 n=tor(R,w,x);
    float e=ed(R,w);
    float2 v=rt(-T*.25,u);
    float o=fb3(float3(v*2.4,T*.2)),m=fb3(float3(v*4.5+o*1.6,x*.4-T*.25));
    float3 c=lerp(float3(.030,.004,.075),float3(.42,.030,.75),ss(.34,.70,m));
    c+=float3(1.1,.52,.10)*pow(ss(.52,.80,m),2.)*.8;
    float s=mod(a+T*.8,TAU)/TAU;
    c+=float3(1.2,.75,.25)*pow(s,12.)*(1.-x*x)*.8;
    c*=.5+.6*(1.-x*x);
    over(c,e);
    vidrio(R,w,.6);
    float3 G=float3(1.05,.66,.22);
    filo(1.184,.014,G);
    filo(1.030,.012,G);
    for(int k=0;k<4;k++) {
        float b=PI*.5*float(k);
        float2 q=p-float2(cos(b),sin(b))*R;
        q=rt(-b,q);
        float l=abs(q.x)/.070+abs(q.y)/.058;
        over(G*.55+G*.6*abanico(T*.4),sat((1.18-l)*.05/PX+.5));
        float fc=q.x>0.?(q.y>0.?.35:1.1):(q.y>0.?.65:.22);
        float tw=pow(.5+.5*sin(T*1.6+float(k)*1.6),8.);
        over(float3(.55,.10,.95)*fc+float3(1.1,.9,1.3)*tw*.7,sat((.80-l)*.05/PX+.5));
    }
    float N=54.;
    float g=a/TAU*N+T*.6,i=mod(floor(g),N);
    float t=frac(T*.35+h1(i));
    float2 q=float2((frac(g)-.5)*TAU/N*r,r-1.03-.17*t);
    float l=length(q);
    glow(float3(1.5,.95,.45)*sin(t*PI)*step(.55,h1(i+7.))*.00016/(l*l+.00018)*ss(.05,.0,l));
}

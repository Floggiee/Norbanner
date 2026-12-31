void frame(float2 p) {
    float R=1.11,w=.086,x;
    tor(R,w,x);
    float e=ed(R,w);
    float2 v=rt(-T*.07,u)*r;
    float o=fbm(float3(v*1.9,T*.05)),m=fbm(float3(v*3.6+o*1.8,3.+T*.04));
    float3 c=lerp(float3(.018,.026,.20),float3(.26,.018,.30),ss(.38,.62,o));
    c=lerp(c,float3(.02,.17,.36),ss(.50,.68,m)*.55);
    c*=.10+1.7*pow(ss(.32,.74,m),1.6);
    c+=float3(.55,.30,.40)*pow(ss(.56,.80,m),3.);
    c*=.5+.6*(1.-x*x);
    over(c+float3(.004,.003,.012),e*.98);
    float2 g=v*30.,i=floor(g),f=frac(g)-.5;
    float h=h2(i);
    glow(float3(1.2,1.25,1.5)*step(.74,h)*ss(.15,.0,length(f-(h22(i)-.5)*.6))*(.25+.75*pow(.5+.5*sin(T*1.8+h*900.),2.))*e);
    vidrio(R,w,.55);
}

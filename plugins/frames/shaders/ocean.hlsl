void frame(float2 p) {
    float R=1.11,w=.082,x;
    tor(R,w,x);
    float e=ed(R,w);
    float2 v=rt(T*.08,u);
    float o=fb3(float3(v*1.8,T*.13+x*.15));
    float k=1.-abs(n3(float3(v*5.+o*2.6,x*.7+T*.3))*2.-1.);
    float3 c=lerp(float3(.001,.014,.055),float3(.003,.085,.19),ss(.32,.68,o));
    c+=float3(.03,.36,.48)*pow(k,8.)*(.25+.9*ss(.4,.65,o));
    float s=dan(a,-T*.5);
    c+=float3(.01,.12,.17)*exp(-s*s*1.6);
    c*=.45+.65*(1.-x*x);
    over(c,e*.98);
    float cell=a/TAU*36.+T*.4,id=mod(floor(cell),36.);
    float2 b=float2((frac(cell)-.5)*TAU/36.*R,(r-R)-(h1(id)-.5)*w);
    float bd=length(b),br=.005+.006*h1(id+7.);
    glow(float3(.5,.9,1.)*ss(.004+PX*.5,.0,abs(bd-br))*.45*step(.6,h1(id+3.))*e);
    vidrio(R,w,.8);
}

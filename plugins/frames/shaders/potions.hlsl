void frame(float2 p) {
    float R=1.108,w=.078,x;
    tor(R,w,x);
    float e=ed(R,w);
    over(float3(.010,.010,.016),e*.92);
    float iz=step(p.x,0.);
    float lv=iz>.5?.50+.42*sin(T*.45):.35+.50*sin(T*.37+2.4);
    float y=p.y-lv-.018*sin(p.x*26.+T*4.)-.012*sin(p.x*41.-T*5.3);
    float m=sat(-y/PX+.5);
    float3 c=iz>.5?float3(.62,.008,.022):float3(.012,.085,.72);
    float n=fb3(float3(p*3.2+float2(0.,-T*.35),T*.2));
    c*=.28+1.5*ss(.3,.75,n);
    c*=.45+.75*(1.-x*x);
    over(c,m*e);
    glow((iz>.5?float3(1.5,.30,.25):float3(.25,.65,1.5))*ss(.026+PX,.0,abs(y))*e*.75);
    float2 bc=float2(a/TAU*46.,0.);
    float i=mod(floor(bc.x),46.);
    float up=frac(T*(.12+.12*h1(i))+h1(i+9.));
    float2 bp=float2((frac(bc.x)-.5)*TAU/46.*R,(r-R)-(up-.5)*w*1.3);
    float bd=length(bp);
    glow(((float3)(.9))*ss(.004+PX*.6,.0,abs(bd-.009))*.35*m*e*sin(up*PI)*step(.45,h1(i+3.)));
    vidrio(R,w,.95);
    for(int k=0;k<2;k++) {
        float s=k==0?1.:-1.;
        float d=abs(p.x);
        if(p.y*s>0.) {
            float xx=clamp(p.x/.052,-1.,1.);
            float3 nn=normalize(float3(xx*.8,x*.6,.75));
            over(env(refl(nn))*float3(.95,.66,.30)*.9+float3(.10,.06,.02),sat((.052-d)/PX+.5)*ed(R,w+.010));
        }
    }
    filo(1.190,.008,float3(.85,.62,.30));
    filo(1.026,.008,float3(.85,.62,.30));
}

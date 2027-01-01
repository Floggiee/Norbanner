void frame(float2 p) {
    float R=1.095,d=abs(r-R);
    float g=T*.35+.5*sin(T*.7);
    float k=dan(a,g);
    float s=ss(-.02,.02,sin(k));
    float3 c=lerp(float3(1.5,.02,.03),float3(.03,.22,1.6),s);
    float v=.92+.08*sin(T*31.)*sin(T*17.);
    float w=max(.021,PX*1.1);
    glow(c*v*(.0095/(d+.014))*ss(.24,.0,d));
    over(lerp(c*.8+.15,lerp(((float3)(1.5))+c*.3,c*.9+.35,chico()),ss(w,w*.35,d)),sat((w-d)/PX+.5));
    for(int i=0;i<2;i++) {
        float b=g+PI*float(i);
        float2 q=p-float2(cos(b),sin(b))*R;
        float l=length(q);
        float fl=.65+.35*n3(float3(T*14.,float(i)*9.,1.));
        glow(float3(1.7,1.5,1.4)*fl*(.0030/(l*l+.0035))*ss(.24,.0,l));
    }
}

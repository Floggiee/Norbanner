import json,sys
r=lambda n:open(n,encoding='utf-8').read()
import re
ps=r('personajes.js'); ids=re.findall(r"\{id:'(\w+)'",ps)
g='const COMUN='+json.dumps(r('comun.glsl'))+',FIN='+json.dumps(r('fin.glsl'))+',GLSL='+json.dumps({i:r(i+'.glsl').replace('//PLACAS',r('placas.glsl')) for i in ids},ensure_ascii=False)+';\n'
open('todo.js','w',encoding='utf-8').write(g+r('motor.js')+ps+'PERSONAJES.forEach(f=>{f.glsl=GLSL[f.id];vida(f)});\n')

open('index.html','w',encoding='utf-8').write(r('pagina.html').replace('/*TODO*/',r('todo.js').replace('</scr','<\\/scr')))

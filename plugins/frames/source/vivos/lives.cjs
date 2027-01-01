/* Writes lives.txt: what each living frame does in the page, to compare the plugin with.
   node lives.cjs > lives.txt */
const fs=require('fs'),path=require('path');
const read=f=>fs.readFileSync(path.join(__dirname,f),'utf8').replace(/\r/g,'');
const helpers=read('motor.js').split('\n').find(l=>l.startsWith('const suave='));
const all=new Function(helpers+'\n'+read('personajes.js')+'\nreturn{PERSONAJES,vida,suave}')();
const keys={dragon:'dragon',tibmec:'sawshark',garras:'claws',acecho:'stalker',parca:'reaper',sables:'sabers',naves:'dogfight',tormenta:'storm',jade:'jade',gato:'cat',koi:'koi',pulpo:'octopus',tiburon:'shark'};
const pointer=n=>{const p=n%900,a=Math.fround(Math.fround(n)/40);return p>=300&&p<600?{at:[Math.fround(Math.fround(Math.cos(a))*Math.fround(.8)),Math.fround(Math.fround(Math.sin(a))*Math.fround(.6))],touch:p%130===0}:null};
for(const one of all.PERSONAJES){const f=all.vida(one);let near=0,m=[0,0];const d=1/30;
  const say=n=>console.log([keys[f.id],n,...[...f.K].map(v=>+v.toFixed(5))].join(' '));say(0);
  for(let n=0;n<1800;n++){const p=pointer(n);if(p)m=p.at;near=all.suave(near,p?1:0,7,d);f.mueve(d,near,m,!!(p&&p.touch));if((n+1)%90===0)say(n+1)}}

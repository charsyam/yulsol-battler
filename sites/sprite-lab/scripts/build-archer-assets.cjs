// Import the generated atlas into the existing 64px game sprite format.
const fs=require('node:fs'),path=require('node:path');
const {createCanvas,loadImage}=require('@napi-rs/canvas');
const root=path.join(__dirname,'../dist/assets/refined');
const poses={idle:[0,0,0,0],walk:[0,1,0,2],dash:[3,1,3,2],attack:[4,5,6,7],hit:[8,8,0,0],knockback:[9,9,8,0],down:[8,9,10,10],jump:[11,12,12,0],ultimate:[4,5,13,13,14,14,7,0]};
const names={idle:'대기',walk:'걷기',dash:'대시',attack:'활 사격',hit:'피격',knockback:'넉백',down:'쓰러짐',jump:'점프',ultimate:'관통 사격'};
(async()=>{
 const game=JSON.parse(fs.readFileSync(path.join(root,'play-manifest.json')));
 const gallery=JSON.parse(fs.readFileSync(path.join(root,'manifest.json')));
 const archer=structuredClone(game.classes.mage),raw=structuredClone(gallery.classes.mage);
 archer.title=raw.title='궁수';
 const atlas=await loadImage(path.join(root,'archer/source-atlas.png'));
 const unit=atlas.width/8;
 const frames={};
 for(const [row,direction]of ['south','east','north','west'].entries()){
  frames[direction]=[];
  for(let pose=0;pose<16;pose++){
   const tile=createCanvas(Math.ceil(unit),Math.ceil(unit)),t=tile.getContext('2d');
   t.drawImage(atlas,Math.round((pose%8)*unit),Math.round((row*2+Math.floor(pose/8))*unit),Math.round(unit),Math.round(unit),0,0,tile.width,tile.height);
   const pixels=t.getImageData(0,0,tile.width,tile.height).data;
   let l=tile.width,r=0,top=tile.height,b=0;
   for(let y=0;y<tile.height;y++)for(let x=0;x<tile.width;x++)if(pixels[(y*tile.width+x)*4+3]>96){l=Math.min(l,x);r=Math.max(r,x+1);top=Math.min(top,y);b=Math.max(b,y+1);}
   if(r<=l)throw Error('Empty atlas cell '+direction+' '+pose);
   const frame=createCanvas(64,64),c=frame.getContext('2d');c.imageSmoothingEnabled=false;
   // Keep the same body scale in every pose, including the horizontal down pose.
   if(pose===0)frames[direction].scale=38/(b-top);
   const scale=frames[direction].scale,w=Math.round((r-l)*scale),h=Math.round((b-top)*scale);
   c.drawImage(tile,l,top,r-l,b-top,Math.round(32-w/2),52-h,w,h);
   frames[direction].push(frame);
  }
  const master='archer/'+direction+'/master.png';
  fs.mkdirSync(path.join(root,'archer',direction),{recursive:true});
  fs.writeFileSync(path.join(root,master),frames[direction][0].toBuffer('image/png'));
  archer.directions[direction].master=raw.directions[direction].master=master;
  raw.directions[direction].actions={};
  for(const [motion,action]of Object.entries(archer.directions[direction].actions)){
   const folder='archer/'+direction+'/'+motion;fs.mkdirSync(path.join(root,folder),{recursive:true});
   const strip=createCanvas(action.frames.length*64,64),c=strip.getContext('2d');c.imageSmoothingEnabled=false;
   const fx=createCanvas(strip.width,64),f=fx.getContext('2d');
   const rawAction=structuredClone(gallery.classes.mage.directions[direction].actions[motion]);
   for(const [index,frame]of action.frames.entries()){
    const image=frames[direction][poses[motion][index]];
    c.drawImage(image,index*64,0);
    fs.writeFileSync(path.join(root,folder,(index+1)+'.png'),image.toBuffer('image/png'));
    rawAction.frames[index].sprite=folder+'/'+(index+1)+'.png';
    const box=game.boxPresets[frame.boxes].hitbox;
    if(box){
     const x=Math.max(1,32+box.x),y=Math.max(1,52+box.y),right=Math.min(63,32+box.x+box.width),bottom=Math.min(63,52+box.y+box.height);
     const horizontal=direction==='east'||direction==='west';
     const cx=index*64+(x+right)/2,cy=(y+bottom)/2,len=(horizontal?right-x:bottom-y)*.85;
     f.save();f.translate(cx,cy);f.rotate({east:0,west:Math.PI,north:-Math.PI/2,south:Math.PI/2}[direction]);
     f.strokeStyle='#b18b55';f.lineWidth=2;f.beginPath();f.moveTo(-len/2,0);f.lineTo(len/2-4,0);f.stroke();
     f.fillStyle='#fff3c9';f.beginPath();f.moveTo(len/2,0);f.lineTo(len/2-6,-3);f.lineTo(len/2-6,3);f.closePath();f.fill();
     f.strokeStyle='#b9d1a4';f.beginPath();f.moveTo(-len/2,0);f.lineTo(-len/2-2,-3);f.moveTo(-len/2,0);f.lineTo(-len/2-2,3);f.stroke();f.restore();
    }
   }
   action.name=rawAction.name=names[motion];action.sheet=rawAction.sheet=folder+'/sheet.png';
   fs.writeFileSync(path.join(root,action.sheet),strip.toBuffer('image/png'));
   if(action.fxSheet){action.fxSheet=rawAction.fxSheet=folder+'/fx-sheet.png';fs.writeFileSync(path.join(root,action.fxSheet),fx.toBuffer('image/png'));}
   raw.directions[direction].actions[motion]=rawAction;
  }
 }
 game.classes.archer=archer;gallery.classes.archer=raw;
 for(const [name,data]of [['play-manifest.json',game],['manifest.json',gallery]])fs.writeFileSync(path.join(root,name),JSON.stringify(data,null,name==='manifest.json'?2:undefined)+'\n');
 console.log('Built archer sprites: four facings, nine base actions, masters, frames and arrow FX.');
})();

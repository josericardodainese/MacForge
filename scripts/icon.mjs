import { mkdirSync, writeFileSync } from 'node:fs';
import { deflateSync } from 'node:zlib';
const size=1024, pixels=Buffer.alloc((size*4+1)*size);
function crc32(buf){let c=0xffffffff;for(const b of buf){c^=b;for(let j=0;j<8;j++)c=(c>>>1)^((c&1)?0xedb88320:0);}return (c^0xffffffff)>>>0;}
function chunk(type,data){const name=Buffer.from(type), len=Buffer.alloc(4), crc=Buffer.alloc(4);len.writeUInt32BE(data.length);crc.writeUInt32BE(crc32(Buffer.concat([name,data])));return Buffer.concat([len,name,data,crc]);}
for(let y=0;y<size;y++)for(let x=0;x<size;x++){
const i=y*(size*4+1)+1+x*4, a=Math.max(Math.abs(x-512)-340,0), b=Math.max(Math.abs(y-512)-340,0);
if(a*a+b*b>130*130)continue;
let c=[24+Math.floor(y/48),33+Math.floor(x/35),57+Math.floor(x/22)];
const bars=[[260,440,90,280],[420,320,90,400],[580,230,90,490],[740,370,70,350]];
if(bars.some(([bx,by,w,h])=>x>=bx&&x<bx+w&&y>=by&&y<by+h))c=[142,211,255];
pixels.set([...c,255],i);
}
const hdr=Buffer.alloc(13);hdr.writeUInt32BE(size,0);hdr.writeUInt32BE(size,4);hdr[8]=8;hdr[9]=6;
mkdirSync('icons',{recursive:true});writeFileSync('icons/source.png',Buffer.concat([Buffer.from([137,80,78,71,13,10,26,10]),chunk('IHDR',hdr),chunk('IDAT',deflateSync(pixels)),chunk('IEND',Buffer.alloc(0))]));
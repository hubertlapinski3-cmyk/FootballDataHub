// @ts-nocheck
// GENERATED from characters.html (the hand-drawn 2D rig) then extended by hand with charLive (blended poses) at the end of the file.
export const DEFS = "\u003cdefs\u003e\r\n  \u003cradialGradient id=\"headG\" cx=\".4\" cy=\".3\" r=\".85\"\u003e\u003cstop offset=\"0\" stop-color=\"#ffffff\"/\u003e\u003cstop offset=\".6\" stop-color=\"#ffffff\"/\u003e\u003cstop offset=\".82\" stop-color=\"#f1ecf0\"/\u003e\u003cstop offset=\".94\" stop-color=\"#d6ccd6\"/\u003e\u003cstop offset=\"1\" stop-color=\"#b8aab8\"/\u003e\u003c/radialGradient\u003e\n  \u003clinearGradient id=\"gloss\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"\u003e\u003cstop offset=\"0\" stop-color=\"#fff\" stop-opacity=\".1\"/\u003e\u003cstop offset=\".55\" stop-color=\"#fff\" stop-opacity=\"0\"/\u003e\u003cstop offset=\"1\" stop-color=\"#1a0820\" stop-opacity=\".2\"/\u003e\u003c/linearGradient\u003e\n  \u003cradialGradient id=\"sheen\" cx=\".3\" cy=\".18\" r=\".55\"\u003e\u003cstop offset=\"0\" stop-color=\"#fff\" stop-opacity=\".12\"/\u003e\u003cstop offset=\"1\" stop-color=\"#fff\" stop-opacity=\"0\"/\u003e\u003c/radialGradient\u003e\n  \u003clinearGradient id=\"rimR\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\".25\"\u003e\u003cstop offset=\".55\" stop-color=\"#ffd0f0\" stop-opacity=\"0\"/\u003e\u003cstop offset=\"1\" stop-color=\"#ffd0f0\" stop-opacity=\".3\"/\u003e\u003c/linearGradient\u003e\n  \u003cfilter id=\"soft2\" x=\"-40%\" y=\"-40%\" width=\"180%\" height=\"180%\"\u003e\u003cfeGaussianBlur stdDeviation=\"3\"/\u003e\u003c/filter\u003e\n  \u003clinearGradient id=\"clothG\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"\u003e\u003cstop offset=\"0\" stop-color=\"#e9dcff\" stop-opacity=\".2\"/\u003e\u003cstop offset=\".45\" stop-color=\"#fff\" stop-opacity=\"0\"/\u003e\u003cstop offset=\"1\" stop-color=\"#120618\" stop-opacity=\".42\"/\u003e\u003c/linearGradient\u003e\r\n  \u003clinearGradient id=\"bodyG\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"\u003e\u003cstop offset=\"0\" stop-color=\"#cfe2ff\" stop-opacity=\".08\"/\u003e\u003cstop offset=\".3\" stop-color=\"#fff\" stop-opacity=\"0\"/\u003e\u003cstop offset=\"1\" stop-color=\"#1a0820\" stop-opacity=\".3\"/\u003e\u003c/linearGradient\u003e\r\n  \u003cfilter id=\"soft4\" x=\"-30%\" y=\"-30%\" width=\"160%\" height=\"160%\"\u003e\u003cfeGaussianBlur stdDeviation=\"7\"/\u003e\u003c/filter\u003e\r\n  \u003cfilter id=\"bloom\" x=\"-20%\" y=\"-20%\" width=\"140%\" height=\"140%\" color-interpolation-filters=\"sRGB\"\u003e\u003cfeComponentTransfer in=\"SourceGraphic\" result=\"s\"\u003e\u003cfeFuncR type=\"gamma\" amplitude=\"1.05\" exponent=\"1.14\"/\u003e\u003cfeFuncG type=\"gamma\" amplitude=\"1.05\" exponent=\"1.14\"/\u003e\u003cfeFuncB type=\"gamma\" amplitude=\"1.05\" exponent=\"1.1\"/\u003e\u003c/feComponentTransfer\u003e\n    \u003cfeColorMatrix in=\"s\" type=\"matrix\" values=\"1 0 0 0 0  0 1 0 0 0  0 0 1 0 0  .55 .7 .35 0 -1.15\" result=\"hi\"/\u003e\u003cfeGaussianBlur in=\"hi\" stdDeviation=\"8\" result=\"g\"/\u003e\u003cfeMerge\u003e\u003cfeMergeNode in=\"s\"/\u003e\u003cfeMergeNode in=\"g\"/\u003e\u003c/feMerge\u003e\u003c/filter\u003e\r\n\u003c/defs\u003e";
const O='#1f1410'; let uid=0;
const tone=(hex,k)=>'rgb('+[1,3,5].map(i=>parseInt(hex.substr(i,2),16)).map(v=>Math.round(k<0?v*(1+k):v+(255-v)*k))+')';
const S=(w=6,extra='')=>`stroke="${O}" stroke-width="${w}" stroke-linejoin="round" stroke-linecap="round" ${extra}`;

/* ---------- face parts (head-local coordinates, head radius 64) ---------- */
const E='#33222b';
const tp=(x1,y1,x2,y2,b,w)=>{const mx=(x1+x2)/2,my=(y1+y2)/2;return `<path d="M${x1},${y1} Q${mx},${my+b+w} ${x2},${y2} Q${mx},${my+b-w} ${x1},${y1}Z" fill="${E}" stroke="${E}" stroke-width="1" stroke-linejoin="round"/>`};
const BROWS={flat:[-22,-22,0],up:[-30,-33,0],angry:[-11,-30,0],sad:[-32,-18,0],raised:[-22,-23,-12],low:[-14,-15,0]};
function brows(t){if(t=='none')return '';const[b,o,l]=BROWS[t];return tp(-16,b,-49,o,-2,2.8)+tp(16,b+l,49,o+l,-2,2.8)}
function eyes(t){let s='';for(const d of[-1,1]){const X=33*d,y=3,
    ticks=tp(X+17*d,y+8,X+5*d,y+11,0,1.6)+tp(X+16*d,y+13,X+7*d,y+15,0,1.4),
    brow=tp(X-12*d,y-29,X+13*d,y-27,-7,2.2);
  if(t=='dot')s+=`<ellipse cx="${X}" cy="${y}" rx="6" ry="8" fill="${E}"/><circle cx="${X-2}" cy="${y-3}" r="1.9" fill="#fff"/>`;
  if(t=='half')s+=tp(X-16*d,y-5,X+16*d,y-6,0,2.6)+`<ellipse cx="${X}" cy="${y+2}" rx="7.5" ry="5" fill="${E}"/>`;
  if(t=='arcUp')s+=tp(X-14*d,y+4,X+14*d,y+4,-11,2.8)+tp(X+17*d,y+7,X+24*d,y+4,0,1.4);
  if(t=='arcDown')s+=tp(X-14*d,y-3,X+14*d,y-1,9,2.8)+tp(X+17*d,y+1,X+24*d,y+5,0,1.4);
  if(t=='line')s+=tp(X-14*d,y,X+14*d,y+1,1,2.6);
  if(t=='wide')s+=`<circle cx="${X}" cy="${y}" r="16" fill="#fff" stroke="${E}" stroke-width="5"/><circle cx="${X+1}" cy="${y-1}" r="18" fill="none" stroke="${E}" stroke-width="1.4"/>`+tp(X-12*d,y-27,X+12*d,y-26,-5,1.8);
  if(t=='squeeze')s+=tp(X-11*d,y-9,X+11*d,y,0,2.4)+tp(X-11*d,y+9,X+11*d,y,0,2.4);
  if(t=='closed')s+=tp(X-15*d,y-1,X+16*d,y+3,3,3.2)+ticks+brow;
  if(t=='heavy')s+=tp(X-15*d,y+2,X+16*d,y+10,2,2.6)+`<ellipse cx="${X}" cy="${y-14}" rx="17" ry="7" transform="rotate(${-8*d} ${X} ${y-14})" fill="${E}"/>`;
  if(t=='squint')s+=tp(X-17*d,y+2,X+22*d,y-5,-1,2.6)+`<ellipse cx="${X-1*d}" cy="${y+6}" rx="9" ry="4.5" fill="${E}"/>`+tp(X-17*d,y+2,X-22*d,y-8,0,1.8)+tp(X-12*d,y-4,X-16*d,y-11,0,1.5)+ticks;
  if(t=='dazed')s+=`<ellipse cx="${X}" cy="${y}" rx="${d<0?22:17}" ry="${d<0?14:11}" fill="#fff" stroke="${E}" stroke-width="4.5"/>`+tp(X-14*d,y-24,X+12*d,y-22,-8,2)+tp(X+24*d,y+12,X+14*d,y+17,0,1.5);
  if(t=='stare')s+=`<circle cx="${X}" cy="${y}" r="19" fill="#fff" stroke="${E}" stroke-width="5.5"/><circle cx="${X+1.5}" cy="${y-1}" r="21" fill="none" stroke="${E}" stroke-width="1.6"/><circle cx="${X-1}" cy="${y+1.5}" r="17.5" fill="none" stroke="${E}" stroke-width="1.2"/>`+tp(X-12*d,y-30,X+12*d,y-29,-5,1.8);
 }return s}
function mouth(t,y){const R='#7a2230';return{none:'',
  line:`<path d="M-9,${y} h18" fill="none" ${S(6)}/>`,
  smile:`<path d="M-14,${y-2} q14,14 28,0" fill="none" ${S(6)}/>`,
  smirk:`<path d="M-10,${y} q12,8 22,-6" fill="none" ${S(6)}/>`,
  frown:`<path d="M-13,${y+5} q13,-13 26,0" fill="none" ${S(6)}/>`,
  open:`<path d="M-17,${y-5} h34 q0,24 -17,24 q-17,0 -17,-24Z" fill="${R}" ${S(5)}/><ellipse cx="0" cy="${y+12}" rx="8" ry="4" fill="#e0707a"/>`,
  o:`<ellipse cx="0" cy="${y+4}" rx="9" ry="12" fill="${R}" ${S(5)}/>`,
  grit:`<rect x="-17" y="${y-6}" width="34" height="15" rx="5" fill="#fff" ${S(5)}/><path d="M-6,${y-6} v15 M6,${y-6} v15" ${S(3)}/>`,
  shout:`<path d="M-15,${y-7} h30 q9,14 5,25 q-20,8 -40,0 q-4,-11 5,-25Z" fill="${R}" ${S(5)}/><path d="M-13,${y-5} h26 l2,6 h-30Z" fill="#fff"/><ellipse cx="0" cy="${y+15}" rx="10" ry="4" fill="#e0707a"/>`,
  wail:`<path d="M-20,${y-6} q20,-8 40,0 q2,30 -20,30 q-22,0 -20,-30Z" fill="${R}" ${S(5)}/><ellipse cx="0" cy="${y+16}" rx="9" ry="5" fill="#e0707a"/>`}[t]}
const EXPR={
  neutral:{b:'flat',e:'dot',m:'line'}, sleepy:{b:'none',e:'closed',m:'none'}, suspicious:{b:'none',e:'squint',m:'none'}, dazed:{b:'none',e:'dazed',m:'none'}, stare:{b:'none',e:'stare',m:'none'}, weary:{b:'none',e:'heavy',m:'none'}, happy:{b:'up',e:'arcUp',m:'open'}, smug:{b:'raised',e:'half',m:'smirk'},
  angry:{b:'angry',e:'dot',m:'grit',x:'anger'}, sad:{b:'sad',e:'arcDown',m:'frown',x:'tear'}, shocked:{b:'up',e:'wide',m:'o',x:'sweat'},
  crying:{b:'sad',e:'squeeze',m:'wail',x:'streams'}, bored:{b:'low',e:'line',m:'line'}};
const EXTRA={
  anger:`<path d="M52,-66 l7,-12 l4,12 l12,-4 l-9,9 l9,9 l-12,-3 l-4,11 l-6,-11 l-11,3 l8,-9 l-8,-9Z" fill="#e23b2e" stroke="${O}" stroke-width="3"/>`,
  tear:`<path d="M-38,13 q9,15 0,22 q-9,-7 0,-22Z" fill="#8fd3ff" stroke="${O}" stroke-width="3"/>`,
  sweat:`<g fill="#8fd3ff" stroke="${O}" stroke-width="3"><path d="M76,-44 q9,15 0,22 q-9,-7 0,-22Z"/><path d="M90,-12 q7,12 0,18 q-7,-6 0,-18Z"/></g>`,
  streams:`<g fill="#8fd3ff" stroke="${O}" stroke-width="3"><path d="M-40,14 q-3,22 -1,40 h13 q3,-18 0,-40Z"/><path d="M27,14 q-3,22 -1,40 h13 q3,-18 0,-40Z"/></g>`};

/* ---------- hair, hats, facial hair ---------- */
function hair(t,c){const hi=`stroke="${tone(c,.28)}" stroke-width="6" fill="none" stroke-linecap="round"`, li=tone(c,.36), g=d=>`<path d="${d}" fill="${c}" ${S(6)}/><path d="${d}" fill="url(#gloss)"/><path d="${d}" fill="url(#sheen)"/>`;
  if(t=='side'){const M="M-80,8 L-85,-30 C-88,-72 -50,-100 -6,-100 C46,-102 88,-72 85,-30 L80,8 L64,6 L66,-22 C60,-40 50,-46 40,-50 L-52,-44 C-60,-36 -66,-26 -66,-20 L-64,6Z",
    R="M-16,-86 C12,-100 60,-90 76,-54 C80,-44 76,-34 68,-29 C56,-48 20,-53 -10,-46 C-19,-56 -21,-73 -16,-86Z",
    Lk="M-11,-88 C-40,-97 -77,-76 -80,-40 C-80,-32 -75,-26 -68,-23 C-60,-42 -40,-51 -15,-50 C-8,-60 -7,-77 -11,-88Z";
    return g(M)+g(Lk)+g(R)+`<g fill="none" stroke-linecap="round"><path d="M-4,-82 C18,-91 48,-85 63,-64" stroke="${li}" stroke-width="8"/><path d="M-24,-83 C-44,-87 -64,-72 -70,-52" stroke="${li}" stroke-width="7"/><path d="M4,-66 C24,-70 46,-64 58,-50" stroke="${O}" stroke-width="3"/><path d="M-30,-66 C-44,-66 -58,-56 -64,-44" stroke="${O}" stroke-width="3"/><path d="M72,-14 L73,2 M-73,-12 L-72,2" stroke="${li}" stroke-width="4"/></g>`}
  if(t=='short'||t=='long'||t=='bun'){const SH="M-78,2 L-83,-30 C-86,-72 -46,-99 0,-99 C46,-99 86,-72 83,-30 L78,2 L65,0 C68,-30 52,-48 30,-52 C12,-42 -12,-42 -30,-52 C-52,-48 -68,-30 -65,0Z";
    return (t=='bun'?`<circle cx="4" cy="-108" r="21" fill="${c}" ${S(6)}/><circle cx="4" cy="-108" r="21" fill="url(#gloss)"/>`:'')+g(SH)+`<g fill="none" stroke-linecap="round"><path d="M-46,-80 C-22,-92 22,-92 46,-80" stroke="${li}" stroke-width="8"/><path d="M-30,-52 C-26,-64 -14,-72 0,-74 M30,-52 C40,-58 52,-56 60,-46" stroke="${O}" stroke-width="3"/><path d="M72,-16 L73,0 M-73,-16 L-72,0" stroke="${li}" stroke-width="4"/></g>`}
  if(t=='curly')return `<g fill="${c}" ${S(6)}><circle cx="-58" cy="-44" r="25"/><circle cx="-27" cy="-76" r="28"/><circle cx="16" cy="-80" r="28"/><circle cx="55" cy="-50" r="25"/></g><path d="M-70,-30 C-46,-86 46,-90 70,-36 C36,-56 -36,-56 -70,-30Z" fill="${c}"/><g fill="none" stroke="${li}" stroke-width="6" stroke-linecap="round"><path d="M-44,-90 q14,-12 30,-6"/><path d="M4,-98 q14,-8 28,0"/><path d="M-72,-56 q4,-10 14,-12"/></g>`;
  if(t=='sides')return `<g fill="${c}" ${S(5)}><path d="M-73,6 C-86,-36 -60,-50 -54,-22 C-56,-6 -62,8 -73,6Z"/><path d="M73,6 C86,-36 60,-50 54,-22 C56,-6 62,8 73,6Z"/></g>`;
  return ''}
const hairBack=(t,c)=>t=='long'?`<path d="M-80,-20 C-94,-104 94,-104 80,-20 L92,72 C58,94 -58,94 -92,72Z" fill="${c}" ${S(6)}/>`:'';
function hat(t,c){
  if(t=='beret'){const B="M-72,-34 C-84,-88 22,-108 64,-74 C82,-58 72,-36 50,-36 C10,-54 -40,-50 -72,-34Z";return `<path d="${B}" fill="${c}" ${S(6)}/><path d="${B}" fill="url(#gloss)"/><path d="${B}" fill="url(#sheen)"/><path d="M-50,-58 C-24,-84 20,-90 46,-72" stroke="${tone(c,.3)}" stroke-width="6" fill="none" stroke-linecap="round"/><path d="M-6,-98 q4,-12 12,-10" fill="none" ${S(5)}/>`}
  if(t=='helmet'){const B="M-74,-16 C-80,-100 80,-100 74,-16 C40,-32 -40,-32 -74,-16Z";return `<path d="${B}" fill="${c}" ${S(6)}/><path d="${B}" fill="url(#gloss)"/><path d="${B}" fill="url(#sheen)"/><path d="M-52,-56 C-30,-84 20,-88 44,-72" stroke="${tone(c,.3)}" stroke-width="6" fill="none" stroke-linecap="round"/>`}
  if(t=='cap'){const B="M-66,-30 C-70,-92 70,-92 66,-30Z";return `<path d="${B}" fill="${c}" ${S(6)}/><path d="${B}" fill="url(#gloss)"/><path d="${B}" fill="url(#sheen)"/><path d="M-76,-30 C-40,-44 40,-44 76,-30 C40,-20 -40,-20 -76,-30Z" fill="${tone(c,-.35)}" ${S(6)}/><circle cx="0" cy="-58" r="9" fill="#f2c23a" ${S(4)}/>`}
  if(t=='tophat')return `<rect x="-42" y="-136" width="84" height="84" rx="6" fill="${c}" ${S(6)}/><rect x="-42" y="-74" width="84" height="14" fill="#c8392f"/><path d="M-74,-52 h148" ${S(14)}/>`;
  if(t=='ghutra'){const B="M-76,-6 C-90,-78 -50,-100 0,-100 C50,-100 90,-78 76,-6 L92,74 C78,88 62,84 58,62 L60,-8 C56,-40 38,-52 0,-52 C-38,-52 -56,-40 -60,-8 L-58,62 C-62,84 -78,88 -92,74Z";return `<path d="${B}" fill="#f4efe6" ${S(6)}/><path d="${B}" fill="url(#gloss)"/><path d="M-70,-36 C-60,10 -64,44 -72,70 M70,-36 C60,10 64,44 72,70" fill="none" stroke="#b9ad9c" stroke-width="4" stroke-linecap="round"/><path d="M-66,-50 C-40,-74 40,-74 66,-50" fill="none" stroke="#1a1410" stroke-width="12" stroke-linecap="round"/><path d="M-50,-62 C-30,-72 20,-74 44,-66" fill="none" stroke="#6a6058" stroke-width="3" stroke-linecap="round"/>`}
  if(t=='crown')return `<path d="M-46,-52 L-54,-100 L-26,-76 L0,-110 L26,-76 L54,-100 L46,-52Z" fill="#f2c23a" ${S(6)}/><circle cx="0" cy="-68" r="7" fill="#e23b2e" stroke="${O}" stroke-width="3"/><circle cx="-28" cy="-62" r="5" fill="#6ec1ff" stroke="${O}" stroke-width="3"/><circle cx="28" cy="-62" r="5" fill="#6ec1ff" stroke="${O}" stroke-width="3"/>`;
  return ''}
function facial(t,c){
  if(t=='moustache'){const Q="M-28,22 C-28,15 -24,11 -20,10 L-13,13 L-7,10 L0,15 L7,10 L13,13 L20,10 C24,11 28,15 28,22 C28,27 26,31 23,34 C22,30 20,27 17,26 C10,24 5,24 0,25 C-5,24 -10,24 -17,26 C-20,27 -22,30 -23,34 C-26,31 -28,27 -28,22Z";
    return `<g transform="translate(0 5)"><path d="${Q}" fill="${c}" stroke="${O}" stroke-width="3.5" stroke-linejoin="miter" stroke-miterlimit="3"/><path d="${Q}" fill="url(#gloss)"/><path d="${Q}" fill="url(#sheen)"/><path d="M-21,15 L-13,18 L-7,15 L0,20 L7,15 L13,18 L21,15" fill="none" stroke="${tone(c,.32)}" stroke-width="2.5" stroke-linecap="round" opacity=".8"/></g>`}
  if(t=='walrus'){const W="M0,8 C-8,-2 -26,-4 -36,6 C-44,14 -44,28 -36,36 C-32,30 -24,27 -14,28 C-8,28 -3,26 0,23 C3,26 8,28 14,28 C24,27 32,30 36,36 C44,28 44,14 36,6 C26,-4 8,-2 0,8Z",k=tone(c,-.25);
    return `<g transform="translate(0 14)"><path d="M-8,37 q8,2 16,0" fill="none" stroke="${O}" stroke-width="3.5" stroke-linecap="round"/><path d="${W}" fill="${k}" stroke="${O}" stroke-width="4" stroke-linejoin="round"/><g fill="none" stroke="${tone(c,.22)}" stroke-width="3" stroke-linecap="round" opacity=".85"><path d="M-7,9 C-15,4 -26,6 -33,15"/><path d="M7,9 C15,4 26,6 33,15"/><path d="M-12,18 C-18,16 -25,18 -30,24"/><path d="M12,18 C18,16 25,18 30,24"/></g></g>`}
  if(t=='big'){const P="M-42,20 C-42,10 -36,4 -30,2 L-21,7 L-12,3 L0,10 L12,3 L21,7 L30,2 C36,4 42,10 42,20 C43,32 39,42 35,50 C33,42 31,35 27,31 C18,27 8,27 0,28 C-8,27 -18,27 -27,31 C-31,35 -33,42 -35,50 C-39,42 -43,32 -42,20Z";
    return `<g transform="translate(0 13)"><path d="${P}" fill="${c}" stroke="${O}" stroke-width="4" stroke-linejoin="miter" stroke-miterlimit="3"/><path d="${P}" fill="url(#gloss)"/><path d="${P}" fill="url(#sheen)"/><g fill="none" stroke-linecap="round"><path d="M-33,9 L-22,13 L-12,9 L0,16 L12,9 L22,13 L33,9" stroke="${tone(c,.32)}" stroke-width="3.5" opacity=".8"/><path d="M-37,24 C-37,32 -36,38 -35,43 M37,24 C37,32 36,38 35,43 M-21,12 L-22,22 M21,12 L22,22 M0,15 L0,23" stroke="${O}" stroke-width="1.6" opacity=".7"/></g></g>`}
  return ''}
const beard=(c)=>{const B="M-82,6 C-50,26 -24,14 0,20 C24,14 50,26 82,6 L82,82 L-82,82Z";return `<path d="${B}" fill="${c}" ${S(5)}/><path d="${B}" fill="url(#gloss)"/><path d="${B}" fill="url(#sheen)"/>`};

/* ---------- body ---------- */
const HEAD="M0,-66 C40,-66 68,-46 72,-8 C76,36 46,64 0,64 C-46,64 -76,36 -72,-8 C-68,-46 -40,-66 0,-66Z";
/* Body drawn the way the source does it: a tall smooth pear (narrow shoulders tucked under the head, hips as wide as the head),
   two short straight legs with ankle blocks, plain tube arms, small mitten hands. Shading is flat: one hard shadow shape and one rim line. */
/* Body measured from the source's standing figures: it is big. Shoulders (with arms) are wider than the head, the torso is a bell that keeps
   widening to the hem, the whole body is about two and a half heads tall, legs are short blocks. Shading is soft and airbrushed. */
const TORSO="M-34,-398 C-58,-394 -80,-372 -86,-340 C-96,-260 -108,-160 -106,-104 C-104,-78 -60,-72 0,-72 C60,-72 104,-78 106,-104 C108,-160 96,-260 86,-340 C80,-372 58,-394 34,-398 C20,-402 -20,-402 -34,-398Z";
const ROBE="M-34,-398 C-58,-394 -80,-372 -86,-340 C-98,-240 -112,-120 -116,-14 L116,-14 C112,-120 98,-240 86,-340 C80,-372 58,-394 34,-398 C20,-402 -20,-402 -34,-398Z";
const IL=(w=3.6)=>`fill="none" stroke="${O}" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round"`;
function outfit(o,id){const c=o.color,a=o.accent||'#c8392f',robe=o.type=='robe',P=robe?ROBE:TORSO,lt=tone(c,.13),dk=tone(c,-.22),pc=o.pants||tone(c,-.18);let d='';
  const mir=s=>s+`<g transform="scale(-1 1)">${s}</g>`;
  const pants=`<path d="M-130,-158 C-60,-140 60,-140 130,-158 L130,-50 L-130,-50Z" fill="${pc}"/><path d="M-130,-158 C-60,-140 60,-140 130,-158" ${IL(4)}/><path d="M0,-142 V-72" ${IL(3)}/>`;
  if(o.type=='suit'){const hl=tone(c,.42);d=pants+`<path d="M-34,-390 L-8,-300 L-12,-160 L-110,-160 C-112,-250 -98,-330 -74,-372Z" fill="#fff" opacity=".07"/>
    <path d="M-34,-410 L2,-286 L36,-410Z" fill="#f3eccd"/><path d="M6,-410 L36,-410 L8,-300Z" fill="#1a0a24" opacity=".13"/>
    ${mir(`<path d="M-34,-408 L-12,-366 L-2,-396Z" fill="#fffbee" ${IL(3.4)}/>`)}
    <path d="M-11,-390 L3,-396 L12,-384 L9,-366 L-7,-364Z" fill="${a}" ${IL(3.4)}/><path d="M-7,-364 L9,-366 L15,-318 L2,-294 L-12,-320Z" fill="${a}" ${IL(3.4)}/><path d="M-2,-358 L-5,-322" stroke="#fff" stroke-width="2.6" opacity=".45" stroke-linecap="round"/>
    <path d="M-37,-408 L0,-286 L-22,-274 L-58,-334 L-44,-346 L-56,-372Z" fill="${lt}" ${IL(4)}/><path d="M-41,-396 L-10,-296" stroke="${hl}" stroke-width="3" stroke-linecap="round" opacity=".8"/>
    <path d="M39,-408 L4,-286 L26,-274 L60,-334 L46,-346 L58,-372Z" fill="${tone(c,.05)}" ${IL(4)}/>
    <path d="M2,-286 L6,-160" ${IL(3.8)}/>
    <g fill="${tone(c,.3)}" stroke="${O}" stroke-width="2.8">${o.db?[-262,-228,-194].map(y=>`<circle cx="-24" cy="${y}" r="5.5"/><circle cx="22" cy="${y}" r="5.5"/>`).join(''):`<circle cx="-10" cy="-246" r="5.5"/><circle cx="-8" cy="-206" r="5.5"/>`}</g>
    <path d="M-92,-214 l40,8" ${IL(3.4)}/><path d="M52,-206 l40,-8" ${IL(3.4)}/>`}  if(o.type=='uniform')d=pants+`<path d="M0,-368 L0,-190" ${IL(3.4)}/>
    ${mir(`<path d="M-30,-404 L-2,-366 L-30,-344 L-48,-380Z" fill="${lt}" ${IL(3.6)}/><path d="M-78,-320 h46 v40 h-46Z" fill="${lt}" ${IL(3.4)}/><path d="M-78,-308 h46" ${IL(3)}/>`)}
    <g fill="#f2c23a" stroke="${O}" stroke-width="2.4"><circle cx="0" cy="-336" r="4.6"/><circle cx="0" cy="-300" r="4.6"/><circle cx="0" cy="-264" r="4.6"/><circle cx="0" cy="-228" r="4.6"/></g>
    <path d="M-130,-200 C-60,-184 60,-184 130,-200 L130,-174 C60,-158 -60,-158 -130,-174Z" fill="#3a2a1c" ${IL(3.6)}/><rect x="-17" y="-196" width="34" height="32" rx="5" fill="#f2c23a" ${IL(3.4)}/>`+(o.medals?`<g stroke="${O}" stroke-width="2.6"><rect x="34" y="-352" width="12" height="18" fill="#e23b2e"/><rect x="46" y="-352" width="12" height="18" fill="#f2c23a"/><rect x="58" y="-352" width="12" height="18" fill="#6ec1ff"/></g>`:'');
  if(o.type=='hoodie')d=pants+`<path d="M-60,-406 C-38,-356 38,-356 60,-406Z" fill="${dk}" ${IL(4)}/>
    ${mir(`<path d="M-12,-366 C-15,-340 -13,-322 -16,-304" fill="none" stroke="#f1e9d4" stroke-width="5" stroke-linecap="round"/>`)}
    <path d="M-54,-266 C-32,-278 32,-278 54,-266 L68,-196 L-68,-196Z" fill="${lt}" ${IL(3.6)}/>
    <path d="M-130,-176 C-60,-158 60,-158 130,-176 L130,-154 C60,-136 -60,-136 -130,-154Z" fill="${dk}" ${IL(3.6)}/>`;
  // football kit: plain, striped or hooped shirt, a V collar in the trim colour, a chest number, shorts (o.pants) and socks (o.socks)
  if(o.type=='kit'){const tr=o.trim||a,W='Arial Black, Arial, Helvetica, sans-serif';
    const bars=o.stripes?[-88,-44,0,44,88].map(x=>`<rect x="${x-12}" y="-410" width="24" height="260" fill="${a}"/>`).join(''):o.hoops?[-380,-320,-260,-200].map(y=>`<rect x="-140" y="${y}" width="280" height="30" fill="${a}"/>`).join(''):o.sash?`<path d="M-120,-420 L-60,-420 L120,-150 L60,-150Z" fill="${a}"/>`:'';
    d=pants+bars+`<path d="M-40,-404 L0,-344 L40,-404" fill="none" stroke="${tr}" stroke-width="14" stroke-linejoin="round"/><path d="M-48,-406 L0,-334 L48,-406" ${IL(3.6)}/>
    ${o.number!=null?`<text x="0" y="-206" font-family="${W}" font-weight="900" font-size="${String(o.number).length>1?96:112}" text-anchor="middle" fill="${o.numColor||tr}" stroke="${O}" stroke-width="5" paint-order="stroke" letter-spacing="-4">${o.number}</text>`:''}
    <path d="M-130,-160 C-60,-146 60,-146 130,-160" stroke="${tone(c,-.3)}" stroke-width="8" fill="none"/>`}
  if(robe)d=`<rect x="-15" y="-410" width="30" height="410" fill="${a}"/><path d="M-15,-410 v410 M15,-410 v410" ${IL(3.4)}/>
    <rect x="-140" y="-46" width="280" height="40" fill="${a}"/><path d="M-140,-46 h280" ${IL(3.4)}/>
    ${mir(`<path d="M-54,-290 C-64,-200 -70,-120 -72,-50" ${IL(3)}/>`)}
`+(o.plain?"":`<path d="M-74,-408 C-56,-346 56,-346 74,-408Z" fill="#f6f0e4" ${IL(4)}/><g fill="${O}"><circle cx="-36" cy="-384" r="3.6"/><circle cx="0" cy="-372" r="3.6"/><circle cx="36" cy="-384" r="3.6"/></g>`);
  // soft airbrushed shading like the source: a glow on the lit shoulder, darkness pooling low and to the right, shadow under the head
  const shade=`<path d="${P}" fill="url(#bodyG)"/><ellipse cx="-46" cy="-320" rx="56" ry="70" fill="#fff" opacity=".09" filter="url(#soft4)"/><ellipse cx="80" cy="-190" rx="56" ry="170" fill="#12061a" opacity=".26" filter="url(#soft4)"/>
    <ellipse cx="0" cy="-70" rx="130" ry="40" fill="#12061a" opacity=".36" filter="url(#soft4)"/><ellipse cx="6" cy="-398" rx="84" ry="30" fill="#12061a" opacity=".55" filter="url(#soft4)"/>
    <path d="M-66,-356 C-82,-280 -92,-200 -92,-112" fill="none" stroke="#fff" stroke-width="9" stroke-linecap="round" opacity=".17" filter="url(#soft2)"/><path d="${P}" fill="none" stroke="url(#rimR)" stroke-width="12" opacity=".6" filter="url(#soft2)"/>`;
  const sk=o.type=='kit'?(o.socks||tone(c,-.1)):pc;const leg=s=>{const m=s*48;return `<path d="M${m-31},-100 L${m-29},-22 L${m+29},-22 L${m+31},-100Z" fill="${sk}" ${S(8)}/>${o.type=='kit'?`<path d="M${m-30},-74 L${m+30},-74 L${m+30},-60 L${m-30},-60Z" fill="#f4eff7"/><path d="M${m-30},-60 h60" ${IL(3)}/><path d="M${m-29},-46 h58" stroke="${o.trim||a}" stroke-width="7"/>`:''}<path d="M${m+10},-100 L${m+12},-22 L${m+29},-22 L${m+31},-100Z" fill="#1a0a24" opacity=".22"/>
    <path d="M${m-35},3 C${m-39},-12 ${m-36},-30 ${m-32},-32 L${m+32},-32 C${m+36},-30 ${m+39},-12 ${m+35},3Z" fill="#2c2228" ${S(8)}/><path d="M${m-24},-20 h22" stroke="#fff" stroke-width="4" opacity=".2" stroke-linecap="round"/><path d="M${m+14},-6 h14" stroke="#ffd0f0" stroke-width="3" opacity="0" stroke-linecap="round"/>`};
  const legs=robe?[-1,1].map(s=>`<path d="M${s*46-30},3 C${s*46-32},-16 ${s*46+32},-16 ${s*46+30},3Z" fill="#2c2228" ${S(8)}/>`).join(''):leg(-1)+leg(1);
  return {legs:`<g data-k="legs">${legs}</g>`,torso:`<path d="${P}" fill="${c}" ${S(9)}/><clipPath id="t${id}"><path d="${P}"/></clipPath><g clip-path="url(#t${id})"><g data-k="chest">${d}</g>${shade}</g><path d="${P}" fill="none" ${S(9)}/>`}}

const POSE={ // hand positions [leftX,leftY,rightX,rightY]
  idle:[-136,-160,136,-160], point:[-136,-160,172,-566], cheer:[-180,-574,180,-574], hips:[-112,-192,112,-192], facepalm:[-136,-160,70,-428], hold:[-136,-160,178,-322], spread:[-262,-300,250,-232]};
const HANDS={idle:['relaxed','drape'],point:['drape','point'],cheer:['cheer','cheer:8'],hips:['hip','hip'],facepalm:['relaxed','open:-38'],hold:['relaxed','fist'],spread:['rest:30','drape:20']};
const SKIN='#f4eff7';
let GEO_OVR=null;const geo=(side,hx,hy,pose)=>GEO_OVR?{sx:side*78,sy:-344,cx:GEO_OVR[side][0],cy:GEO_OVR[side][1]}:geo0(side,hx,hy,pose);const geo0=(side,hx,hy,pose)=>{const sx=side*78,sy=-344,sp=pose=='spread',bend=sp?26:pose=='hips'?74:hy>-200?22:40;if(pose=='hold'&&hy<-200)return{sx,sy,cx:sx+side*72,cy:sy+112};if(pose=='facepalm'&&hy<-400)return{sx,sy,cx:sx+side*62,cy:sy+58};return{sx,sy,cx:(sx+hx)/2+side*bend,cy:(sy+hy)/2+(sp?-58:hy<-400?40:12)}};function tube(g,hx,hy,t0,t1,w,w1=w){const L=[],R=[];for(let i=0;i<=14;i++){const k=i/14,t=t0+(t1-t0)*k,u=1-t,x=u*u*g.sx+2*u*t*g.cx+t*t*hx,y=u*u*g.sy+2*u*t*g.cy+t*t*hy;
    let tx=2*u*(g.cx-g.sx)+2*t*(hx-g.cx),ty=2*u*(g.cy-g.sy)+2*t*(hy-g.cy);const n=Math.hypot(tx,ty)||1;tx/=n;ty/=n;const ww=w+(w1-w)*k;
    L.push(`${(x-ty*ww).toFixed(1)},${(y+tx*ww).toFixed(1)}`);R.unshift(`${(x+ty*ww).toFixed(1)},${(y-tx*ww).toFixed(1)}`)}
  return `<path d="M${L.join(' L')} L${R.join(' L')}Z"/>`}
/* Sleeve traced from the podium reference: a thick rounded tube that narrows a little to the wrist, a soft pale band of light along its
   upper edge, darkness along the underside, and two tapered crease wedges biting in at the elbow. The sleeve has no outline where it joins
   the jacket, so the shoulder is one piece with the torso; the outer edge is outlined from the shoulder top, the inner edge from the armpit down. */
function arm(side,hx,hy,o,pose){const id=++uid,c=o.color,g=geo(side,hx,hy,pose),short=o.sleeve=='short',W0=29,W1=short?29:26,T1=short?.46:1;
  const pt=t=>{const u=1-t,x=u*u*g.sx+2*u*t*g.cx+t*t*hx,y=u*u*g.sy+2*u*t*g.cy+t*t*hy;let tx=2*u*(g.cx-g.sx)+2*t*(hx-g.cx),ty=2*u*(g.cy-g.sy)+2*t*(hy-g.cy);const n=Math.hypot(tx,ty)||1;return{x,y,tx:tx/n,ty:ty/n}};
  const two=(sh,fill)=>`<g fill="none" stroke="${O}" stroke-width="17" stroke-linejoin="round">${sh}</g><g fill="${fill}">${sh}</g>`;
  const bx=Math.min(g.sx,g.cx,hx)-70,by=Math.min(g.sy,g.cy,hy)-70,bw=Math.max(g.sx,g.cx,hx)-bx+70,bh=Math.max(g.sy,g.cy,hy)-by+70;
  const shadeOf=(sh,fill,light,dark,k)=>`<clipPath id="ac${id}${k}">${sh}</clipPath><clipPath id="ad${id}${k}" transform="translate(-9 -8)">${sh}</clipPath>
    <g clip-path="url(#ac${id}${k})"><g filter="url(#soft4)"><rect x="${bx}" y="${by}" width="${bw}" height="${bh}" fill="${dark}"/><g fill="${light}" transform="translate(-9 -8)">${sh}</g><g clip-path="url(#ad${id}${k})"><g fill="${fill}" transform="translate(11 10)">${sh}</g></g></g></g>`;
  const sleeve=`<circle cx="${g.sx}" cy="${g.sy}" r="${W0}"/>`+tube(g,hx,hy,0,T1,W0,W1);
  // which edge of the tube faces away from the body
  const m=pt(.3*T1),sgn=Math.abs(m.x-m.ty*W0)>Math.abs(m.x+m.ty*W0)?1:-1; // +1: the L edge (p - n*w) is the outer one
  const edge=(s,t0)=>{const a=[];for(let i=0;i<=16;i++){const t=t0+(T1-t0)*i/16,p=pt(t),w=W0+(W1-W0)*(t/T1);a.push(`${(p.x-s*p.ty*w).toFixed(1)},${(p.y+s*p.tx*w).toFixed(1)}`)}return a};
  const p0=pt(0),cap=[];for(let i=0;i<6;i++){const an=i/6*Math.PI/2,vx=-p0.tx*Math.cos(an)+(-sgn*p0.ty)*Math.sin(an),vy=-p0.ty*Math.cos(an)+(sgn*p0.tx)*Math.sin(an);cap.push(`${(g.sx+vx*W0).toFixed(1)},${(g.sy+vy*W0).toFixed(1)}`)}
  const outer=cap.concat(edge(sgn,0)),inner=edge(-sgn,.24*T1);
  const line=`<g fill="none" stroke="${O}" stroke-width="9" stroke-linejoin="round" stroke-linecap="round"><path d="M${outer.join(' L')}"/><path d="M${inner.join(' L')}"/>${short?`<path d="M${outer[outer.length-1]} L${inner[inner.length-1]}"/>`:''}</g>`;
  // elbow creases: wedges from the underside edge toward the middle of the sleeve
  const crease=t=>{const p=pt(t);let nx=-p.ty,ny=p.tx;if(ny<0||(Math.abs(ny)<.3&&nx*side<0)){nx=-nx;ny=-ny}const w=W0-2;
    return `<path d="M${(p.x+nx*w-p.tx*4).toFixed(1)},${(p.y+ny*w-p.ty*4).toFixed(1)} L${(p.x-nx*2+p.tx*7).toFixed(1)},${(p.y-ny*2+p.ty*7).toFixed(1)} L${(p.x+nx*w+p.tx*4).toFixed(1)},${(p.y+ny*w+p.ty*4).toFixed(1)}Z" fill="${O}"/>`};
  const run=(dx,dy)=>{const a=[];for(let i=0;i<=10;i++){const p=pt((.1+.72*i/10)*T1);a.push(`${(p.x+dx).toFixed(1)},${(p.y+dy).toFixed(1)}`)}return a.join(' L')};
  const spec=`<g clip-path="url(#ac${id}c)"><path d="M${run(-11,-12)}" fill="none" stroke="#fff" stroke-width="5" stroke-linecap="round" opacity=".1" filter="url(#soft2)"/><path d="M${run(17,15)}" fill="none" stroke="#ffc4ee" stroke-width="6" stroke-linecap="round" opacity="0" filter="url(#soft2)"/></g>`;
  const skin=tube(g,hx,hy,.3,1,19,18);
  return (short?two(skin,SKIN)+shadeOf(skin,SKIN,'#ffffff','#b9afc4','s'):'')+`<g fill="${c}">${sleeve}</g>`+shadeOf(sleeve,c,tone(c,.14),tone(c,-.3),'c')+spec+line+(short?'':crease(.46)+crease(.58))}/* Hands traced from the podium reference: big white gloves with a broad palm, fat fingers that taper to sharp tips and stay bunched together,
   a pointed triangular thumb, tapered wedge lines, a thick outline and a large hard lavender shadow. */
/* Hands, built from parts like a cartoon glove: a palm, four separate fingers and a thumb. Each finger is its own tapered, round-tipped
   shape with a base point, a direction, a length and a curl, so every pose places and bends the fingers individually and they overlap naturally.
   Local space: the wrist is at the origin, +y runs along the forearm toward the fingertips, +x is the thumb side. */
const PALM="M-15,-8 C-20,0 -22,10 -21,20 C-20,28 20,28 21,20 C22,10 20,0 15,-8Z";
const fing=(bx,by,ang,len,w0,w1,curl=0)=>{const r=Math.PI/180,a0=ang*r,a1=(ang+curl)*r,h=len/2,P0=[bx,by],P1=[bx+Math.sin(a0)*h,by+Math.cos(a0)*h],P2=[P1[0]+Math.sin(a1)*h,P1[1]+Math.cos(a1)*h],L=[],R=[];
  for(let i=0;i<=8;i++){const t=i/8,u=1-t,x=u*u*P0[0]+2*u*t*P1[0]+t*t*P2[0],y=u*u*P0[1]+2*u*t*P1[1]+t*t*P2[1];
    let tx=2*u*(P1[0]-P0[0])+2*t*(P2[0]-P1[0]),ty=2*u*(P1[1]-P0[1])+2*t*(P2[1]-P1[1]);const n=Math.hypot(tx,ty)||1;tx/=n;ty/=n;const w=(w0+(w1-w0)*t)/2;
    L.push([x-ty*w,y+tx*w]);R.unshift([x+ty*w,y-tx*w]);
    if(i==8)for(let k=1;k<6;k++){const an=Math.PI*k/6;L.push([x+(-ty*Math.cos(an)+tx*Math.sin(an))*w,y+(tx*Math.cos(an)+ty*Math.sin(an))*w])}}
  return L.concat(R).map(p=>p[0].toFixed(1)+','+p[1].toFixed(1)).join(' L')};
// fingers: [baseX, baseY, direction°, length, base width, tip width, curl°] from little finger to index; t = thumb; front = thumb lies over the fingers
const KNUCK=[[-13.5,20,-4,8,12.5,11.5,20],[-4.5,22,0,9,12.5,11.5,20],[4.5,22,2,9,12.5,11.5,20],[13.5,20,4,8,12.5,11.5,20]];
const HSHAPE={
  relaxed:{f:[[-13.5,19,-5,15,12.5,9.5,14],[-4.5,21,-2,21,12.5,9.5,11],[4.5,21,1,23,12.5,9.5,8],[13.5,19,3,19,12.5,9.5,6]],t:[16,0,42,19,13,9.5,-28]},
  rest:{f:[[-13.5,19,-10,16,12.5,9.5,6],[-4.5,21,-4,22,12.5,9.5,4],[4.5,21,3,24,12.5,9.5,2],[13.5,19,9,20,12.5,9.5,0]],t:[16,0,52,20,13,9.5,-22]},
  drape:{f:[[-13.5,19,-4,11,12.5,10.5,36],[-4.5,21,-1,14,12.5,10.5,33],[4.5,21,2,15,12.5,10.5,30],[13.5,19,4,13,12.5,10.5,28]],t:[16,0,36,15,13,10,-25]},
  open:{f:[[-13.5,18,-17,19,12.5,9.5,0],[-4.5,21,-6,25,12.5,9.5,0],[4.5,21,5,27,12.5,9.5,0],[13.5,18,15,23,12.5,9.5,0]],t:[16,0,62,21,13,9.5,-14]},
  cheer:{f:[[-13.5,18,-18,19,12.5,9.5,-3],[-4.5,21,-6,25,12.5,9.5,-1],[4.5,21,5,27,12.5,9.5,1],[13.5,18,16,23,12.5,9.5,3]],t:[16,0,64,21,13,9.5,-14]},
  hip:{f:KNUCK,t:[-17,0,-55,17,13,10,20]},
  fist:{f:KNUCK,t:[19,-2,8,20,13,10,-55],front:1},
  point:{f:[KNUCK[0],KNUCK[1],KNUCK[2],[13.5,18,0,34,12,10,0]],t:[19,-2,8,20,13,10,-55],front:1}};
function hand(side,hx,hy,o,pose,type){const id=++uid,g=geo(side,hx,hy,pose),[ty,ro]=(type||'relaxed').split(':'),h=HSHAPE[ty],a=Math.atan2(hy-g.cy,hx-g.cx)-Math.PI/2+side*(+ro||0)*Math.PI/180,short=o.sleeve=='short';
  // light comes from the upper left of the screen whichever way the hand is turned; the far side of every part falls into a hard lavender shadow
  const sd=Math.cos(a)<0?-side:side,lx=-5,ly=-4,ox=(-sd*(lx*Math.cos(a)+ly*Math.sin(a))).toFixed(1),oy=(-lx*Math.sin(a)+ly*Math.cos(a)).toFixed(1);
  const fs=h.f.map(v=>fing(...v)),closed=d=>`<path d="M${d}Z"/>`;
  const part=(shape,k)=>`<g fill="none" ${S(9)}>${shape}</g><clipPath id="hc${id}${k}">${shape}</clipPath><g fill="#cdc6d0">${shape}</g><g clip-path="url(#hc${id}${k})"><g fill="#fff" transform="translate(${ox} ${oy})">${shape}</g>${k=='m'?`<ellipse cx="0" cy="-8" rx="24" ry="9" fill="#5a4670" opacity=".5" filter="url(#soft2)"/>`:''}</g>`;
  const thumb=part(closed(fing(...h.t)),'t'), main=part(`<path d="${PALM}"/>`+fs.map(closed).join(''),'m');
  // the lines between the fingers run a little way into the palm, the way knuckle lines are drawn
  const lines=`<g ${IL(2.6)}>${fs.map(d=>`<path d="M${d}"/>`).join('')}</g>`;
  // the open end of the sleeve sits over the wrist so the hand reads as coming out of it
  const end=short?'':`<path d="M-17.9,-22 L17.9,-22 L17.9,-8 C7,-4 -7,-4 -17.9,-8Z" fill="${tone(o.color,-.26)}"/><path d="M-17.9,-8 C-7,-4 7,-4 17.9,-8" ${IL(3.6)}/><path d="M-17.9,-22 V-8 M17.9,-22 V-8" ${IL(5.2)}/>`;
  return `<g transform="translate(${hx} ${hy}) rotate(${(a*180/Math.PI).toFixed(1)}) scale(${-sd*1.45} 1.45)">${h.front?'':thumb}${main}${lines}${h.front?thumb:''}${end}</g>`}
const PROP={
  mic:(x,y)=>`<g transform="translate(${x} ${y}) rotate(-20)"><rect x="-6" y="-34" width="12" height="46" rx="5" fill="#3b3540" ${S(4)}/><circle cx="0" cy="-44" r="14" fill="#9aa0a8" ${S(5)}/></g>`,
  flag:(x,y)=>`<g transform="translate(${x} ${y})"><line x1="0" y1="20" x2="0" y2="-90" ${S(6)}/><path d="M0,-90 L60,-82 L60,-48 L0,-56Z" fill="#f2c23a" ${S(5)}/><circle cx="26" cy="-70" r="6" fill="#d9981a"/></g>`,
  ball:(x,y)=>`<g transform="translate(${x} ${y-30})"><circle r="34" fill="#fbfbf7" ${S(5)}/><path d="M0,-12 L11,-4 L7,10 L-7,10 L-11,-4Z" fill="${O}"/><path d="M0,-12 V-33 M11,-4 L31,-11 M7,10 L19,27 M-7,10 L-19,27 M-11,-4 L-31,-11" stroke="${O}" stroke-width="3"/></g>`,
  trophy:(x,y)=>`<g transform="translate(${x} ${y})"><path d="M-30,-96 h60 c0,40 -14,58 -30,62 c-16,-4 -30,-22 -30,-62Z" fill="#f2c23a" ${S(5)}/><path d="M-30,-86 c-22,0 -22,30 2,30 M30,-86 c22,0 22,30 -2,30" fill="none" ${S(5)}/><rect x="-8" y="-34" width="16" height="22" fill="#d9981a" ${S(4)}/><rect x="-24" y="-12" width="48" height="16" rx="3" fill="#3b3540" ${S(4)}/></g>`,
  paper:(x,y)=>`<g transform="translate(${x-6} ${y}) rotate(8)"><rect x="-26" y="-56" width="52" height="66" rx="4" fill="#fbf3dc" ${S(5)}/><path d="M-14,-40 h28 M-14,-26 h22 M-14,-12 h26" stroke="${O}" stroke-width="4" opacity=".5" stroke-linecap="round"/></g>`};

/* ---------- full character: origin at the feet, about 290 tall ---------- */
function character(c,expr,pose,L){const id=++uid,e=(L&&L.e)||EXPR[expr||c.expr||'neutral'],p=(L&&L.hands)||POSE[pose||c.pose||'idle'],oc=c.outfit.color,bl=L?L.blink:1,mo=L?L.mouthOpen:1;
  const my=(c.facial=='big'||c.facial=='walrus')?62:c.facial?51:c.beard?40:30, hc=c.hairColor||'#5a3a24';
  const head=`<g data-k="head"><g transform="translate(0 -462) scale(1.42)"><g class="bob" style="animation-delay:-${(id%7)*.3}s">
    <g data-k="hairB">${hairBack(c.hair,hc)}</g>
    <path d="${HEAD}" fill="url(#headG)"/><clipPath id="h${id}"><path d="${HEAD}"/></clipPath>
    <g clip-path="url(#h${id})"><g data-k="shade"><ellipse cx="0" cy="-50" rx="84" ry="20" fill="#7a7078" opacity=".3" filter="url(#soft4)"/><ellipse cx="34" cy="50" rx="70" ry="38" fill="#dcd6dc" opacity=".45" filter="url(#soft4)"/><ellipse cx="6" cy="76" rx="80" ry="24" fill="#a69ca6" opacity=".4" filter="url(#soft4)"/>
      <ellipse cx="-30" cy="-12" rx="26" ry="20" fill="#fff" opacity=".9" filter="url(#soft4)"/><path d="M-72,-34 C-80,6 -68,42 -40,58" fill="none" stroke="#cfe8ff" stroke-width="9" stroke-linecap="round" filter="url(#soft4)"/>
      <path d="${HEAD}" fill="none" stroke="url(#rimR)" stroke-width="13" filter="url(#soft2)"/><ellipse cx="-44" cy="26" rx="15" ry="9" fill="#ff9fc0" opacity="0" filter="url(#soft4)"/><ellipse cx="44" cy="26" rx="15" ry="9" fill="#ff9fc0" opacity="0" filter="url(#soft4)"/></g><g data-k="jaw">${c.beard?beard(hc):''}</g></g>
    <path d="${HEAD}" fill="none" ${S(8)}/>
    <g data-k="hairF">${hair(c.hair,hc)}</g><g data-k="hat"><g transform="scale(1.2 1.14)">${hat(c.hat,c.hatColor||'#7a5a3a')}</g></g>
    <g data-k="face">${c.glasses?`<g fill="rgba(210,235,255,.55)" ${S(4.5)}><circle cx="-33" cy="3" r="19"/><circle cx="33" cy="3" r="19"/><line x1="-14" y1="3" x2="14" y2="3"/></g><path d="M-45,-5 l9,-8 M-40,1 l5,-4 M21,-5 l9,-8 M26,1 l5,-4" stroke="#fff" stroke-width="3" stroke-linecap="round" opacity=".85"/>`:''}
    ${brows(e.b)}<g transform="translate(0 3) scale(1 ${bl}) translate(0 -3)">${eyes(e.e)}</g><g transform="translate(0 ${my}) scale(1 ${mo}) translate(0 ${-my})">${mouth(c.facial=='walrus'&&['grit','line','frown','smirk','smile'].includes(e.m)?'none':c.facial=='moustache'&&e.m=='grit'?'frown':e.m,my)}</g>${facial(c.facial,hc)}${e.x?EXTRA[e.x]:''}</g>
  </g></g></g>`;
  // a held thing sits in the fist, which is a little way past the wrist along the forearm
  const hg=geo(1,p[2],p[3],'hold'),hd=Math.hypot(p[2]-hg.cx,p[3]-hg.cy)||1,prop=c.prop&&(pose||c.pose)=='hold'?PROP[c.prop](p[2]+(p[2]-hg.cx)/hd*24,p[3]+(p[3]-hg.cy)/hd*24):'';
  const po=pose||c.pose||'idle', ht=(L&&L.ht)||HANDS[po], of=outfit(c.outfit,id), br='<g class="breathe">';
  const slv=(sd,hx,hy)=>{const g=geo(sd,hx,hy,po),sh=c.outfit.sleeve=='short';return `<circle cx="${g.sx}" cy="${g.sy}" r="29"/>`+tube(g,hx,hy,0,sh?.46:1,29,sh?29:26)};
  return `<ellipse cx="0" cy="5" rx="136" ry="19" fill="#1a0820" opacity=".3" filter="url(#soft2)"/><ellipse cx="0" cy="4" rx="92" ry="9" fill="#12061a" opacity=".5" filter="url(#soft2)"/>${of.legs}${br}${of.torso}
    <g clip-path="url(#t${id})"><g fill="#12061a" opacity=".26" filter="url(#soft4)" transform="translate(7 13)">${slv(-1,p[0],p[1])}${slv(1,p[2],p[3])}</g></g>
    <g data-k="armL">${arm(-1,p[0],p[1],c.outfit,po)}</g><g data-k="armR">${arm(1,p[2],p[3],c.outfit,po)}</g></g>${head}<g class="breathe hands"><g data-k="armR">${prop}</g><g data-k="armL">${hand(-1,p[0],p[1],c.outfit,po,ht[0])}</g><g data-k="armR">${hand(1,p[2],p[3],c.outfit,po,ht[1])}</g></g>`}

/* ---------- fake 3D: every part sits at its own depth and slides by a different amount as the head turns ----------
   yaw -1..1 = look left..right, pitch -1..1 = look up..down */
function turn(el,yaw=0,pitch=0){const a=Math.abs(yaw),f=n=>n.toFixed(2),m={
    head:`translate(${f(yaw*9)} ${f(pitch*3)}) rotate(${f(yaw*2.5)} 0 -390)`,
    hairB:`translate(${f(-yaw*13)} ${f(-pitch*6)})`, shade:`translate(${f(-yaw*14)} ${f(-pitch*8)})`,
    jaw:`translate(${f(yaw*11)} ${f(pitch*6)})`, hairF:`translate(${f(yaw*6)} ${f(pitch*4)}) scale(${f(1-a*.03)} 1)`, hat:`translate(${f(yaw*4)} ${f(-pitch*3)})`,
    face:`translate(${f(yaw*19)} ${f(pitch*11)}) scale(${f(1-a*.08)} ${f(1-Math.abs(pitch)*.05)})`,
    chest:`translate(${f(yaw*11)} 0)`, legs:`translate(${f(-yaw*3)} 0)`,
    armL:`translate(${f(yaw*(yaw>0?8:3))} ${f(yaw>0?yaw*2:0)})`, armR:`translate(${f(yaw*(yaw<0?8:3))} ${f(yaw<0?-yaw*2:0)})`};
  el.querySelectorAll('[data-k]').forEach(n=>n.setAttribute('transform',m[n.dataset.k]))}

export const charSVG = (c, expr, pose, px = 2) => '<svg xmlns="http://www.w3.org/2000/svg" viewBox="-330 -700 660 720" width="' + 660 * px + '" height="' + 720 * px + '">' + DEFS + xml(character(c, expr, pose)) + '</svg>';
// HTML keeps the first of two fill attributes; XML rejects the tag, so drop the second one
const xml = (s) => { let p; do { p = s; s = s.replace(/(<[^>]*\sfill="[^"]*"[^>]*?)\sfill="none"/g, '$1'); } while (s !== p); return s; };

/* ---------- live puppet: any in-between of two drawings, for smooth animation ----------
   st = { a:{pose,expr}, b:{pose,expr}, k (pose blend, may overshoot 1), ke (face blend 0..1), blink (1 open .. 0 shut), mouth (override),
          mouthOpen (0..1), yaw, pitch (head turn -1..1), tilt (head, degrees), dy (head, units), sway:[lx,ly,rx,ry] } */
const lerp=(a,b,k)=>a+(b-a)*k, lerpA=(A,B,k)=>A.map((v,i)=>lerp(v,B[i],k));
// a hand swings around its shoulder (angle and reach blend), so a raised arm travels out and up instead of sliding through the body
const swing=(side,A,B,k)=>{const sx=side*78,sy=-344,ax=(A[0]-sx)*side,ay=A[1]-sy,bx=(B[0]-sx)*side,by=B[1]-sy,an=lerp(Math.atan2(ay,ax),Math.atan2(by,bx),k),r=lerp(Math.hypot(ax,ay),Math.hypot(bx,by),k);return[sx+side*Math.cos(an)*r,sy+Math.sin(an)*r]};
const elbow=(side,H,pose)=>{const g=geo0(side,H[0],H[1],pose);return[g.cx-(g.sx+H[0])/2,g.cy-(g.sy+H[1])/2]};
export const charLive=(c,st,px=2)=>{uid=0;const A=st.a,B=st.b||st.a,k=st.b?st.k:0,ke=st.b?st.ke:0,PA=POSE[A.pose],PB=POSE[B.pose],sw=st.sway||[0,0,0,0],hands=[],ovr={},ht=[];
  [-1,1].forEach((side,i)=>{const HA=[PA[i*2],PA[i*2+1]],HB=[PB[i*2],PB[i*2+1]],ks=(side<0&&st.b&&st.kL!=null)?st.kL:k,h=swing(side,HA,HB,ks),kc=Math.max(0,Math.min(1,ks)),e=lerpA(elbow(side,HA,A.pose),elbow(side,HB,B.pose),kc);
    h[0]+=sw[i*2];h[1]+=sw[i*2+1];hands.push(h[0],h[1]);ovr[side]=[(side*78+h[0])/2+e[0],(-344+h[1])/2+e[1]];
    const[ta,ra]=HANDS[A.pose][i].split(':'),[tb,rb]=HANDS[B.pose][i].split(':'),sa=HSHAPE[ta],sb=HSHAPE[tb];
    HSHAPE['L'+i]={f:sa.f.map((f,j)=>lerpA(f,sb.f[j],kc)),t:lerpA(sa.t,sb.t,kc),front:(kc<.5?sa:sb).front};ht.push('L'+i+':'+lerp(+ra||0,+rb||0,kc).toFixed(1))});
  const ea=EXPR[A.expr],eb=EXPR[B.expr],pick=ke<.5?ea:eb;let b=pick.b;if(BROWS[ea.b]&&BROWS[eb.b]){BROWS.L=lerpA(BROWS[ea.b],BROWS[eb.b],ke);b='L'}
  const yaw=st.yaw||0,pitch=st.pitch||0,a=Math.abs(yaw),f=n=>n.toFixed(2),m={
    head:`rotate(${f(st.tilt||0)} 0 -400) translate(${f(yaw*9)} ${f(pitch*3+(st.dy||0))}) rotate(${f(yaw*2.5)} 0 -390)`,
    hairB:`translate(${f(-yaw*13)} ${f(-pitch*6)})`,shade:`translate(${f(-yaw*14)} ${f(-pitch*8)})`,jaw:`translate(${f(yaw*11)} ${f(pitch*6)})`,
    hairF:`translate(${f(yaw*6)} ${f(pitch*4)}) scale(${f(1-a*.03)} 1)`,hat:`translate(${f(yaw*4)} ${f(-pitch*3)})`,
    face:`translate(${f(yaw*19)} ${f(pitch*11)}) scale(${f(1-a*.08)} ${f(1-Math.abs(pitch)*.05)})`,chest:`translate(${f(yaw*11)} 0)`,legs:`translate(${f(-yaw*3)} 0)`,
    armL:`translate(${f(yaw*(yaw>0?8:3))} ${f(yaw>0?yaw*2:0)})`,armR:`translate(${f(yaw*(yaw<0?8:3))} ${f(yaw<0?-yaw*2:0)})`};
  GEO_OVR=ovr;let s;try{s=character(c,null,A.pose,{e:{b,e:pick.e,m:st.mouth||pick.m,x:pick.x},hands,ht,blink:Math.max(.08,st.blink==null?1:st.blink),mouthOpen:Math.max(.15,st.mouthOpen==null?1:st.mouthOpen)})}finally{GEO_OVR=null}
  s=s.replace(/data-k="(\w+)"/g,(q,n)=>m[n]?`data-k="${n}" transform="${m[n]}"`:q);
  return '<svg xmlns="http://www.w3.org/2000/svg" viewBox="-330 -700 660 720" width="'+660*px+'" height="'+720*px+'">'+DEFS+xml(s)+'</svg>'};
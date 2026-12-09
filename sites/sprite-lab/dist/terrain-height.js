// Feet coordinates stay on the map plane; elevation is their height above it.
const terrainJumpMs = 455;
function obstacleElevation(prop) { return prop.elevation ?? Infinity; }
function terrainBodyOverlaps(state,prop) {
  return state.x-8 < prop.x+prop.width && state.x+8 > prop.x
    && state.y-5 < prop.y+prop.height && state.y+6 > prop.y;
}
function terrainSupport(state,props,ceiling=state.elevation??0) {
  if(ceiling<=0)return 0;
  let floor=0;
  for(const prop of props)if(prop.standable && obstacleElevation(prop)<=ceiling+.01 && terrainBodyOverlaps(state,prop))floor=Math.max(floor,obstacleElevation(prop));
  return floor;
}
function terrainJumpHeight(origin,elapsed) {
  if(elapsed<=terrainJumpMs)return origin+Math.sin(Math.PI*elapsed/terrainJumpMs)*24;
  const seconds=(elapsed-terrainJumpMs)/1000;
  return origin-24*Math.PI/terrainJumpMs*1000*seconds-450*seconds*seconds;
}
function beginTerrainJump(state) { state.jumpOrigin=state.elevation??0;state.jumpMs=0; }
function landTerrain(state,floor) { state.jumpMs=null;state.groundElevation=floor;state.elevation=floor;state.jumpOrigin=floor; }
function advanceTerrainHeight(state,elapsed,props) {
  if(state.jumpMs==null)return;
  const nextTime=state.jumpMs+elapsed,next=terrainJumpHeight(state.jumpOrigin??0,nextTime);
  const floor=terrainSupport(state,props,Math.max(state.elevation??0,next));
  if(nextTime>=terrainJumpMs/2 && next<=floor+.01)landTerrain(state,floor);
  else {state.jumpMs=nextTime;state.elevation=next;}
}
function settleTerrainHeight(state,props) {
  const floor=terrainSupport(state,props);
  if(state.jumpMs==null) {
    if(floor+.01<(state.groundElevation??0)){
      state.jumpOrigin=state.elevation;state.jumpMs=terrainJumpMs;state.groundElevation=floor;
    }else{state.groundElevation=floor;state.elevation=floor;}
  } else if(state.jumpMs>=terrainJumpMs/2 && (state.elevation??0)<=floor+.01)landTerrain(state,floor);
}
function terrainDrawDepth(state,props) {
  if(!(state.elevation>0))return state.y;
  let depth=state.y;
  for(const prop of props)if(obstacleElevation(prop)<=(state.elevation??0)+.01 && terrainBodyOverlaps(state,prop))depth=Math.max(depth,prop.y+prop.height+.1);
  return depth;
}
function attackElevation(actor,air=false) {
  const floor=actor.groundElevation??0;
  return floor+((actor.elevation??0)-floor)*(air ? .45 : 1);
}

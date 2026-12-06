const diagonalFacing = Object.freeze({
  northeast: { source: "north", angle: Math.PI / 4, lean: -Math.SQRT1_2 * .18 },
  northwest: { source: "north", angle: -Math.PI / 4, lean: Math.SQRT1_2 * .18 },
  southeast: { source: "south", angle: -Math.PI / 4, lean: -Math.SQRT1_2 * .18 },
  southwest: { source: "south", angle: Math.PI / 4, lean: Math.SQRT1_2 * .18 },
});

function spriteDirection(direction) {
  return diagonalFacing[direction]?.source ?? direction;
}

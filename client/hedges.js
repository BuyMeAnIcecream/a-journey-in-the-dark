// The ragged sides of walls that don't end at their square's border: the garden's hedges, whose
// leaves stick out over the floor and into the dark behind them. Only looks: the server knows a
// hedge as a wall like any other. A location has them when it names an `edge_north` (see
// Location in config.rs); the halls' stone walls have lit rims instead.
(function () {
    function has(place) {
        return !!place.edge_north;
    }

    // Each edge piece lies half on the wall and half on the square beside it, so it is drawn
    // half a square off the grid. `wallSide(x, y)` says what shows of the wall there ('face',
    // 'top' or null for none), and `drawPiece(ctx, pieceId, x, y)` draws a piece.
    function draw(ctx, place, view, wallSide, drawPiece) {
        if (!has(place)) return;
        for (let y = view.minY - 1; y <= view.maxY + 1; y++) {
            for (let x = view.minX - 1; x <= view.maxX + 1; x++) {
                const side = wallSide(x, y);
                // The map can end right behind a face, but the hedge doesn't: its top goes on past it
                const pastView = x < view.minX || x > view.maxX || y < view.minY || y > view.maxY;
                if (side === 'top' && pastView) drawPiece(ctx, place.wall, x, y);
                if (side === 'top') drawTopEdges(ctx, place, x, y, wallSide, drawPiece);
                else if (side === 'face') drawFaceEdges(ctx, place, x, y, wallSide, drawPiece);
            }
        }
    }

    // A top has leaves on every side but where the hedge goes on, or turns down into its face
    function drawTopEdges(ctx, place, x, y, wallSide, drawPiece) {
        if (!wallSide(x, y - 1)) drawPiece(ctx, place.edge_north, x, y - 0.5);
        if (!wallSide(x, y + 1)) drawPiece(ctx, place.edge_south, x, y + 0.5);
        if (wallSide(x - 1, y) !== 'top') drawPiece(ctx, place.edge_west, x - 0.5, y);
        if (wallSide(x + 1, y) !== 'top') drawPiece(ctx, place.edge_east, x + 0.5, y);
    }

    // A face has them at its two ends, and along the back of a hedge one square thick
    function drawFaceEdges(ctx, place, x, y, wallSide, drawPiece) {
        if (!wallSide(x, y - 1)) drawPiece(ctx, place.edge_north, x, y - 0.5);
        if (!wallSide(x - 1, y)) drawPiece(ctx, place.face_edge_west, x - 0.5, y);
        if (!wallSide(x + 1, y)) drawPiece(ctx, place.face_edge_east, x + 0.5, y);
    }

    window.Hedges = { has, draw };
})();

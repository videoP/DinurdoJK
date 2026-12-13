CoastalPresentation djk_coastal_cell(uint k) {
    uint addr = 16u + 64u * k;
    CoastalPresentation cell;
    cell.previous = asfloat(coastal_surface.Load4(addr));
    cell.current = asfloat(coastal_surface.Load4(addr+16u));
    cell.slopes = asfloat(coastal_surface.Load4(addr+32u));
    cell.accounting = asfloat(coastal_surface.Load4(addr+48u));
    return cell;
}

uint coastal_hash(int2 coordinate) {
    return (uint(coordinate.x)*73856093u)^(uint(coordinate.y)*19349663u);
}

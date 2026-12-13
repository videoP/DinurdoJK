

CoastalPresentation djk_coastal_record(uint k) { uint at = 16u + k*64u; CoastalPresentation r; r.previous=asfloat(coastal_surface.Load4(at)); r.current=asfloat(coastal_surface.Load4(at+16u)); r.slopes=asfloat(coastal_surface.Load4(at+32u)); r.accounting=asfloat(coastal_surface.Load4(at+48u)); return r; }

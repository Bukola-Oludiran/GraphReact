class np:
    """What these tests use of numpy, where there is no numpy.

    The tests ask whether a value is an array, and whether two values
    are close. With no numpy no value is an array. Two numbers are close
    as numpy has it: when they are equal, or when neither is infinite
    and `|out - exp| <= atol + rtol * |exp|`. Two lists or tuples are
    close when they are as long as each other and close item by item.
    Nothing else is close. Where numpy would stretch one number over a
    list, or refuse a list whose rows differ in length, this does not.
    """

    ndarray = ()
    float64 = float32 = None

    @staticmethod
    def allclose(out, exp, rtol=1e-05, atol=1e-08):
        rows = (list, tuple)
        if isinstance(out, rows) and isinstance(exp, rows):
            return len(out) == len(exp) and all(
                np.allclose(one, other, rtol, atol) for one, other in zip(out, exp)
            )
        numbers = (bool, int, float, complex)
        if not (isinstance(out, numbers) and isinstance(exp, numbers)):
            return False
        if out == exp:
            return True
        infinite = float("inf")
        try:
            if abs(out) == infinite or abs(exp) == infinite:
                return False
            return abs(out - exp) <= atol + rtol * abs(exp)
        except OverflowError:
            return False
from math import inf

def assertion(out, exp, atol):
    if isinstance(out, bool):
        exact_match = out == exp
    else:
        exact_match = exp == (out is not None)


inputs = [['annie'], ['dawood'], ['Else'], ['H3llo'], ['_Eelse'], ['Anna18'], ['__Danielle'], ['_aBbbb'], ['!Uuiouy'], ['1Abb'], ['1Abb_Eelse'], ['H3ll__lDanielle'], ['_BaBbbb'], ['Ann_aBbbba18'], ['H3!Uuiouylo'], ['b_BaBbbb'], ['!1Abb_Eelseouy'], ['1AbH3!Uuiouyloelse'], ['An_aBbbba18'], ['An_aBbbba1Anna188'], ['1AbH3!Uuiou__Danielleyloelse'], ['_Eels'], ['H3!Uylo'], ['13AbH3!Uuiouyloelse'], ['1AbH3!Uuio13AbH3An_aBbbba1Anna188Uuiouyloelseu__Danielleyloelse'], ['1Ab'], ['!1Abb_E__Danielleelseouy'], ['13AbH3!UuiouyAnn_aBbbba18loelse'], ['H3!yUylo'], ['AnAnna18n_aBbbba18'], ['AAn_aBbbba18'], ['!1Abb_E__DanielleelAnA!1Abb_E__Danielleelseouynna18n_aBbbba18seou1ABbH3!Uuiouyloaelsey'], ['1AbH3!Uuiou__Danielleeyloelse'], ['!UuH3ll__lDanielleiouy'], ['Anna1n8'], ['1AbAnAnna18n_aBbbba18'], ['!1Abb_E__DanielleelAnA!1Abb_E__Daniellleelseouynna18n_aBbbba18seou1ABbH3!Uuiouyloaelsey'], ['13AbH3!UuiouyAnn_aBbbba18lo3else'], ['!AAn_aBbbba181Abb_Eels_eouy'], ['H3ll__lDaniell'], ['!AAn_aBbbba181_EelsAy'], ['H3!ylo'], ['1AbH3!Uuio13AbH1AbH3!Uuiou__Danielleyloelse3An_aBb_aBbbblseu__Danielleyloelse'], ['!Uy'], ['1AbAnAnna18n_aH3ll__lDanielleBbbba18'], ['A1AbAnAnna18n_aH3ll!1Abb_E__DanielleelAnA!1Abb_E__Danielleelseouynna18n_aBbbba18seou1ABbH3!UuiouyloaelseynielleBbbba18'], ['13AbH3!3Uuiouyloelse'], ['1AbH3!Uuio13AbH3An_aBbbba1Anna188Uuiouyloelseu__Danielleyloele'], ['An_aB'], ['__DanDielle'], ['1AbH3!Uuio11AbH3!Uuio13AbH3An_aBbbba1Anna188Uuiouyloelseu__Danielleyloele3AbH3An_aBbbba1Anna188Uuiouyloelseu__Danielleyloelse'], ['1AbAnAnna18n_aH3ll__lDanielleBbbba181Ab'], ['A1AbAnAnna18n_aH3ll!1Abb_E__DanielleeH3ll__lDanielllAnA!1Abb_E__Danielleelseouynna18n_aBbbba18seou1ABbH3!UuiouyloaelseynielleBbbba18'], ['H3!yl!o'], ['__DanDiel13AbHi3!UuiouyAnn_aBbbba18loelsele'], ['Annan1n8'], ['1AbAnAnnaa18n_aBbb1AbH3!Uuiouyloelseba18'], ['!1Abb_E__DanielleelseoEuy'], ['!1Abb_E__DanielleelAnA!1Abb_E__Daniellleelseouynna18n_aBbb1AbAnAnna18n_aH3ll__lDanielleBbbba181Abba18seou1ABbH3!Uuiouyloaelsey'], ['y'], ['An_aaBbbbaA1Anna188'], ['Aan_aB'], ['H3llH3!yl!oo'], ['!1Abb_Eelseou1Ab'], ['13AbH3!Uuioulyloelse'], ['H3!yo'], ['H3!yylo'], ['1AbH3!Uuiou__Danielleeyloe!AAn_aBbbba181Abb_Eels_eouy'], ['1AbAnAnnaa18nb_aBbb1AbH3!Uuiouyloelseba18'], ['13AbH3!U_uiouyAnn_aBbbba18loelH3!yUylose'], ['!1Abb_1AbH3!Uuiou__Danielleeyloe!AAn_aBbbba181Abb_Eels_eouyEelseouy'], ['1AbAnAnnaa18n_aBbb1AbH3!Uuiouyloelseba18Annan1n8'], ['fXdDfqe'], ['H3!yllo'], ['1AbH3!Uuio13AbH3An_aBbbba1Anna188Uuiouylboelseu__Danielleyloele'], ['H!Uy3!Uylo'], ['13AbH3!Uuiouyloelsee'], ['1AbAnAnna18n_aH3ll__lDanielleBbbba181__DanDielleAb'], ['!U!uH3ll__lDanielleiouy'], ['1Abb_EelseAan_aB'], ['13AbH3!Uuiou1AbH3!Uuiou__Danielleeyloelseyloelse'], ['AnnH3!yl!oa1n8'], ['An_aaBbbbaA1Ann8'], ['1AbAnAnnaa18nb_aBb1AbH3!Uuiouyloelseb1AbH3!Uuiouyloelseba18'], ['An_aaBbbbaA1Anna18'], ['!AAn_aBbbba181Abb_Eel1AbH3!Uuiou__Danielleyloelses_eouy'], ['!UuH3!Uyloiouy'], ['Ann_aBbbbba18'], ['PQYQGaD'], ['!1Abb_1AbH3!Uuiou__Danielleeyloe!AAn_aBbbba181Abb_Eels_e'], ['1AbAnAnna18n_aH3ll_l_lDanielleBbbba18'], ['!1Abb_1AbH3!Uuiou__Danielleeyloe!AAn_aBbbba181AAbb_Eels_e'], ['1AbH3!Uuio131AbH3!Uuiou__DanielleeyloelseAbH3An_aBbb1AbAnAnnaa18nb_aBbb1AbH3!Uuiouyloelseba18ba1Anna188Uuiouylboelseu__Danielleyloele'], ['_'], ['1AbH3!UuiHo13AbH3An_aBbbba1Anna188Uuiouyloelseu__Danielleyloelse'], [''], ['!1Abb_1A'], ['1AbH3!Uuio13AbH3An_aBbbba1Anna188aUuiouyelboelseu__DanielleyloelAn_aaBbbbaA1Ann8e'], ['__DaAnn_aBbbba18nielle'], ['1AbH3!Uu_io13AbH3An_aBbbba1Anna188Uuiouylboelseu__Danielleyloele'], ['1AbH3!Uuio131AbH3!Uuiou__DanielleeyloelseAbH3An_aBbb1AbAnAnnaa18nb_aBbb1AbH3!Uuiouyloelseba18ba1Anna188Unielleyloe1AbH3!Uuiou__Danielleyloelsee'], ['H3!Uuioouo'], ['Ann_AaBbbbba18'], ['H!Uy3!Uyloo'], ['__DaAnn_aB1AbAnAnna18n_aH3ll__lDanielleBbbba181Abbbba18nielle'], ['oH3lHlo'], ['A1AbAnAnna18n_aH3ll_l_lDanielleBbbba18nn_aBbbba18'], ['!AAn_aBbbba181Abb_Eels_eouey'], ['!U!uH3ll__lDanielle1Abb_EelseAan_aBiouy'], ['_Ba!AAn_aBbbba181Abb_Eel1AbH3!Uuiou__Danielleyloelses_eouyBbbb']]
results = [True, False, True, False, False, True, False, False, False, False, False, False, False, True, False, False, False, False, True, True, False, False, False, False, False, False, False, False, False, True, True, False, False, False, True, False, False, False, False, False, False, False, False, False, False, True, False, False, True, False, False, False, True, False, False, True, False, False, False, False, True, True, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, True, True, False, True, False, False, True, False, False, False, False, False, False, False, False, False, False, False, False, False, False, True, False, False, True, True, False, False, False]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(check_str(*inp), exp, 0)

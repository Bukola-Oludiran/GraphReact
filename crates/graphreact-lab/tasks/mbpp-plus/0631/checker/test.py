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

def is_floats(x) -> bool:
    # check if it is float; List[float]; Tuple[float]
    if isinstance(x, float):
        return True
    if isinstance(x, (list, tuple)):
        return all(isinstance(i, float) for i in x)
    if isinstance(x, np.ndarray):
        return x.dtype == np.float64 or x.dtype == np.float32
    return False


def assertion(out, exp, atol):
    if atol == 0 and is_floats(exp):
        atol = 1e-6
    if out != exp and atol != 0:
        assert np.allclose(out, exp, rtol=1e-07, atol=atol)
    else:
        assert out == exp, f"out: {out}, exp: {exp}"


inputs = [['Jumanji The Jungle'], ['The_Avengers'], ['Fast and Furious'], [''], ['abcdefg'], ['  Jumanji The Jungle  '], ['        '], ['Hello, world!'], ['12345'], ['world!'], ['HelloThe, wolrld!'], ['BeWEijdkI'], ['BeWEidkI'], ['  Jumanji The JungJunglele  '], ['BeWEijkdkI'], ['abcdecfg'], ['abcdecfgJungle'], ['  Jumanji The JungJgunglele  '], ['BeWEijkdkIHeoThe,'], ['HelloThe, ,wolrld!'], ['HlelloThe, ,wolrld!'], ['HelloThe, Hwolrld!'], ['bRZaAd'], ['Hello,'], ['41234'], ['BeTheWEijkdkIHeoThe,'], ['JungJgunglele'], ['BeWEijkdhe,'], ['JungJgwolrld!unglele'], ['kHi'], ['BkeTheWEijkdkIHeoThe,'], ['BeWEijkdhBeTheWEijkdkIHeoThe,e,'], ['HlTelloThe,'], ['B,wolrld!jkdhBeTheWEEijkdkIHeoThe,e,'], ['jBeWEijkdhe,'], ['BJungJgunglele  Jumanji The JungJgunglele  eWEijkdhe,'], ['  Jumanji The JungJgunglele  abcdefg'], ['worl!'], ['BeWEijkdhBeTheWEijkdabcdefgkIHeoThe,e,'], ['world!bRZaAd'], ['BeTheWEijkdkIHeoThee,'], ['BBeWEijkdhBeTheWEijkdabcdefgkIHeoThe,e,eWEijkdhe,'], ['BeTheWEijdkIHeoThee,kHi'], ['d  Jumanji The JungJgunglele  abcdefg'], ['  JuBeWEijkdhBeTheWEijkdabcdefgkIHeoThe,e,lelle  '], ['BeWE  Jumanji The Jungle  ijjkdhe,'], ['afg'], ['  Jumanji The JuJungJunglelengJunglele  '], ['eWEijkdhe,'], ['wBeWEijkdkIHeoThe,orl!'], ['Theijkdhe,'], ['JungJgBkeTheWEijkdkIHeoThe,wolrld!unglele'], ['wBeWEijkdkIwBeWEijHelloThe, ,wolrld!e,orl!HeoThe,orl!'], ['  Jumanji The JungJung  Jumanji The JungJunglele  lele  '], ['HlelloThe,'], ['B,wolrld!jkdhBeTheWEEijkdkIHJungJgBkeTheWEijkdkIHeoThe,wolrld!ungleleThe,e,'], ['  Jumanji  '], ['BeBTheWEijkdkIHeoThe,'], ['  JuBeWEijkdhBeTheWEiijkdabce e '], ['JuBeWEijkdhBeTheWEiijkdabce'], ['BeWEijkdhBeTheWEij  Jumanji The Jungle  kdkIHeoThe,e,'], ['HelloThe,'], ['BeWEihjkdhBeTheWEijkdkIHeoThe,e,'], ['JJungJgwolJumanjinglele'], ['JungBeWE  Jumanji The Jungle  ijjkdhe,Jgunglele'], ['dBeWEijdkI'], ['ijjkdhe,'], ['4123afg4'], ['Hello,abcdecfg world!'], ['JuJukHingJunglHello,elengJunglele'], ['w!BeWEijkdkIwBeWEijHelloThe, ,wolrld!e,orl!HeoThe,orl!'], ['ijjkdheJ,JgunglelJungJung'], ['HelloThe, ,wwolrld!'], ['JungJgHello, world!unglele'], ['kkHi'], ['4123afg4BeWEijkdhe,'], ['JungJung'], ['wBeWEijkdkIwBeWEijHellooThe,'], ['JuJungJunglelengJunglele'], ['JuJungJafgunglelengJunglele'], ['JuBeWEabcdefgijkdhBeTheWEiijkdabce'], ['kHHelloThe, Hwolrld!i'], ['BeTheTheee,'], ['JuBeWEabcdefgijkdhBeTheWEiijkdabceBxSULfV'], ['BeTheTheeekHHelloThe,'], ['wBeWEijkdkIwBeWEijBHellooThe,'], ['Bele'], ['Ju  Jumanji The JungJung  Jumanji The JungJunglele  lele  JungJunglelengJunglele'], ['B,wolrld!jkdhBeTheWEEijkd,kIHeoThe,e,'], ['wworAd'], ['uYzKuQBHee'], ['w!BeWEijkEijHeolloTjhe,'], ['BeWEijkdhBeTheWEijkdabcdefgkIHeoworld!bRZaAdThe,e,'], ['  Jumanji The JungJgunglele cdefg'], ['  Jumanji The JungJu Jumanji The JungJunglele  lele  '], ['BBeTheWEijkdkIHeoThe,eWEijkdhBeTheWEij'], ['lHlelleoThe,'], ['BeTheWEijdkIHeoTheeJungJungllelengJunglele,kHi'], ['BeWhEijikdhBeTheWEijkdabcdefgkIHeoworld!bRZaAdThe,de,'], ['wwBeTheWEijdkIHeoThee,kHiirAd'], ['kk'], ['HelloThe,JuJungJunglelengJunglele'], ['HelloTBeWhEijikdhBeTheWEijkdabcdefgkIHeoworld!bRZaAdThe,de,,wolrld!'], ['  Jumanji The JungabcdecfgJung  Jumanji The JungJunglele  lele  '], ['JuBeWEijkjdhBeTheWEiijkdabce'], ['BeWEiijdkI'], ['  Jumanji The JungJgunglele '], ['  JuBeWEijkdhBeTheWEijkdabcdefgkIHeoThe,e,lell '], ['HelloThe,JuJungJunglelengJukkHiele']]
results = ['Jumanji_The_Jungle', 'The Avengers', 'Fast_and_Furious', '', 'abcdefg', '__Jumanji_The_Jungle__', '________', 'Hello,_world!', '12345', 'world!', 'HelloThe,_wolrld!', 'BeWEijdkI', 'BeWEidkI', '__Jumanji_The_JungJunglele__', 'BeWEijkdkI', 'abcdecfg', 'abcdecfgJungle', '__Jumanji_The_JungJgunglele__', 'BeWEijkdkIHeoThe,', 'HelloThe,_,wolrld!', 'HlelloThe,_,wolrld!', 'HelloThe,_Hwolrld!', 'bRZaAd', 'Hello,', '41234', 'BeTheWEijkdkIHeoThe,', 'JungJgunglele', 'BeWEijkdhe,', 'JungJgwolrld!unglele', 'kHi', 'BkeTheWEijkdkIHeoThe,', 'BeWEijkdhBeTheWEijkdkIHeoThe,e,', 'HlTelloThe,', 'B,wolrld!jkdhBeTheWEEijkdkIHeoThe,e,', 'jBeWEijkdhe,', 'BJungJgunglele__Jumanji_The_JungJgunglele__eWEijkdhe,', '__Jumanji_The_JungJgunglele__abcdefg', 'worl!', 'BeWEijkdhBeTheWEijkdabcdefgkIHeoThe,e,', 'world!bRZaAd', 'BeTheWEijkdkIHeoThee,', 'BBeWEijkdhBeTheWEijkdabcdefgkIHeoThe,e,eWEijkdhe,', 'BeTheWEijdkIHeoThee,kHi', 'd__Jumanji_The_JungJgunglele__abcdefg', '__JuBeWEijkdhBeTheWEijkdabcdefgkIHeoThe,e,lelle__', 'BeWE__Jumanji_The_Jungle__ijjkdhe,', 'afg', '__Jumanji_The_JuJungJunglelengJunglele__', 'eWEijkdhe,', 'wBeWEijkdkIHeoThe,orl!', 'Theijkdhe,', 'JungJgBkeTheWEijkdkIHeoThe,wolrld!unglele', 'wBeWEijkdkIwBeWEijHelloThe,_,wolrld!e,orl!HeoThe,orl!', '__Jumanji_The_JungJung__Jumanji_The_JungJunglele__lele__', 'HlelloThe,', 'B,wolrld!jkdhBeTheWEEijkdkIHJungJgBkeTheWEijkdkIHeoThe,wolrld!ungleleThe,e,', '__Jumanji__', 'BeBTheWEijkdkIHeoThe,', '__JuBeWEijkdhBeTheWEiijkdabce_e_', 'JuBeWEijkdhBeTheWEiijkdabce', 'BeWEijkdhBeTheWEij__Jumanji_The_Jungle__kdkIHeoThe,e,', 'HelloThe,', 'BeWEihjkdhBeTheWEijkdkIHeoThe,e,', 'JJungJgwolJumanjinglele', 'JungBeWE__Jumanji_The_Jungle__ijjkdhe,Jgunglele', 'dBeWEijdkI', 'ijjkdhe,', '4123afg4', 'Hello,abcdecfg_world!', 'JuJukHingJunglHello,elengJunglele', 'w!BeWEijkdkIwBeWEijHelloThe,_,wolrld!e,orl!HeoThe,orl!', 'ijjkdheJ,JgunglelJungJung', 'HelloThe,_,wwolrld!', 'JungJgHello,_world!unglele', 'kkHi', '4123afg4BeWEijkdhe,', 'JungJung', 'wBeWEijkdkIwBeWEijHellooThe,', 'JuJungJunglelengJunglele', 'JuJungJafgunglelengJunglele', 'JuBeWEabcdefgijkdhBeTheWEiijkdabce', 'kHHelloThe,_Hwolrld!i', 'BeTheTheee,', 'JuBeWEabcdefgijkdhBeTheWEiijkdabceBxSULfV', 'BeTheTheeekHHelloThe,', 'wBeWEijkdkIwBeWEijBHellooThe,', 'Bele', 'Ju__Jumanji_The_JungJung__Jumanji_The_JungJunglele__lele__JungJunglelengJunglele', 'B,wolrld!jkdhBeTheWEEijkd,kIHeoThe,e,', 'wworAd', 'uYzKuQBHee', 'w!BeWEijkEijHeolloTjhe,', 'BeWEijkdhBeTheWEijkdabcdefgkIHeoworld!bRZaAdThe,e,', '__Jumanji_The_JungJgunglele_cdefg', '__Jumanji_The_JungJu_Jumanji_The_JungJunglele__lele__', 'BBeTheWEijkdkIHeoThe,eWEijkdhBeTheWEij', 'lHlelleoThe,', 'BeTheWEijdkIHeoTheeJungJungllelengJunglele,kHi', 'BeWhEijikdhBeTheWEijkdabcdefgkIHeoworld!bRZaAdThe,de,', 'wwBeTheWEijdkIHeoThee,kHiirAd', 'kk', 'HelloThe,JuJungJunglelengJunglele', 'HelloTBeWhEijikdhBeTheWEijkdabcdefgkIHeoworld!bRZaAdThe,de,,wolrld!', '__Jumanji_The_JungabcdecfgJung__Jumanji_The_JungJunglele__lele__', 'JuBeWEijkjdhBeTheWEiijkdabce', 'BeWEiijdkI', '__Jumanji_The_JungJgunglele_', '__JuBeWEijkdhBeTheWEijkdabcdefgkIHeoThe,e,lell_', 'HelloThe,JuJungJunglelengJukkHiele']
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(replace_spaces(*inp), exp, 0)

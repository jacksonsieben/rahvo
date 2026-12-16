import type { Messages } from './en';

/** Português (Brasil). */
export const ptBR: Messages = {
  'app.loading': 'Carregando o Rahvo…',
  'app.unreachable': 'O Rahvo não consegue falar com o servidor.',
  'app.retry': 'Tentar de novo',

  'nav.main': 'Principal',
  'nav.home': 'Rahvo, o mês',
  'nav.month': 'Mês',
  'nav.transactions': 'Transações',
  'nav.review': 'Revisão',
  'nav.accounts': 'Contas',
  'nav.settings': 'Ajustes',
  'nav.admin': 'Admin',
  'nav.back': 'Voltar ao mês',

  'auth.email': 'E-mail',
  'auth.password': 'Senha',
  'auth.name': 'Seu nome',
  'auth.show_password': 'Mostrar a senha',
  'auth.hide_password': 'Esconder a senha',
  'auth.working': 'Um momento…',

  'account.menu': 'Conta e ajustes · {name}',
  'account.signed_in_with_password': 'Entrou com e-mail e senha',
  'account.signed_in_with': 'Entrou com {provider}',
  'account.yours': 'Sua conta',
  'account.yours_text': 'E-mail, senha, aparelhos conectados',
  'account.settings_text': 'Tema, idioma, moeda',
  'account.later': 'A tela da sua conta chega numa próxima versão do Rahvo.',

  'sheet.close': 'Fechar',

  'amounts.hidden': 'Valor escondido. Toque para mostrar.',

  'server.title': 'Onde está o seu Rahvo?',
  'server.title_short': 'Servidor',
  'server.lead':
    'O Rahvo roda no seu próprio servidor. Digite o endereço em que você o abre no navegador.',
  'server.address': 'Endereço do servidor',
  'server.hint': 'O mesmo endereço funciona em todos os aparelhos.',
  'server.check': 'Verificar endereço',
  'server.not_an_address': 'Digite um endereço da web, como https://rahvo.example.com.',
  'server.unreachable': 'Nenhum Rahvo responde neste endereço.',
  'server.bad_certificate': 'O certificado não é válido.',
  'server.too_old': 'Este Rahvo é antigo demais para este app (precisa da {version} ou mais nova).',
  'server.found': 'Rahvo {version} encontrado.',
  'server.found_new': 'Este servidor ainda não tem usuários: você vai criar o primeiro.',
  'server.found_users': 'Entre com a sua conta nele.',
  'server.continue': 'Continuar',
  'server.pill': 'Servidor',
  'server.change': 'Trocar de servidor',

  'sign_in.title': 'Entrar',
  'sign_in.submit': 'Entrar',
  'sign_in.failed': 'E-mail ou senha errados.',
  'sign_in.wait': 'Tentativas demais. Espere {seconds} s e tente de novo.',
  'sign_in.forgot': 'Esqueceu a senha? Peça a quem cuida deste servidor para redefini-la.',
  'sign_in.no_account': 'Ainda não tem conta?',
  'sign_in.sign_up': 'Criar uma conta',
  'sign_in.or': 'ou',
  'sign_in.with': 'Continuar com {provider}',

  'setup.title': 'Boas-vindas ao Rahvo',
  'setup.title_short': 'Boas-vindas',
  'setup.lead':
    'Este servidor ainda não tem usuários. A conta que você criar agora cuida dele: depois você pode adicionar outras pessoas, em Ajustes.',
  'setup.code': 'Código de instalação',
  'setup.code_hint':
    'Aparece no log do servidor na primeira vez que o Rahvo inicia. Prova que é você quem cuida deste servidor.',
  'setup.code_wrong': 'Este não é o código que está no log do servidor.',
  'setup.email_hint': 'Você entra com ele. Nada é enviado para ele.',
  'setup.password_hint':
    'Pelo menos 12 caracteres. Uma frase é mais fácil de lembrar que símbolos.',
  'setup.submit': 'Criar conta',

  'sign_up.title': 'Criar uma conta',
  'sign_up.submit': 'Criar conta',
  'sign_up.have_account': 'Já tem uma conta?',
  'sign_up.sign_in': 'Entrar',

  'error.email_invalid': 'Isto não parece um endereço de e-mail.',
  'error.name_missing': 'Escreva seu nome.',
  'error.name_too_long': 'Este nome é longo demais.',
  'error.password_too_short': 'A senha precisa de pelo menos 12 caracteres.',
  'error.password_too_long': 'Esta senha é longa demais.',
  'error.email_taken': 'Alguém neste servidor já usa este e-mail.',
  'error.sign_up_closed':
    'Este servidor não aceita contas novas. Peça a quem cuida dele para adicionar você.',
  'error.setup_done': 'Este servidor já tem a primeira conta. Entre com ela.',
  'error.setup_needed':
    'Este servidor ainda não tem conta: crie a primeira com o código de instalação.',
  'error.oauth_no_account':
    'Nenhuma conta neste servidor usa o e-mail da sua conta {provider}. Peça a quem cuida do servidor para adicionar você.',
  'error.oauth_email_unconfirmed':
    '{provider} não diz que seu e-mail está confirmado. Confirme lá e tente de novo.',
  'error.oauth_account_unconfirmed':
    'A conta com este e-mail foi criada com uma senha. Entre com a senha.',
  'error.oauth_other_linked':
    'Sua conta aqui já está ligada a outra conta {provider}. Use aquela, ou sua senha.',
  'error.oauth_cancelled': 'Você não terminou de entrar com {provider}.',
  'error.oauth_expired': 'Entrar com {provider} demorou demais. Tente de novo.',
  'error.oauth_failed': 'Não deu para entrar com {provider}. Tente de novo, ou use sua senha.',
  'error.generic': 'Algo deu errado. Tente de novo.',

  'month.period': '1–{last} {month} · mês do calendário',
  'month.free_now': 'Livre agora',
  'month.no_value': 'ainda sem valor',
  'month.free_now_empty':
    'O Rahvo calcula isto com as suas transações e o seu plano. Conecte um banco para começar.',
  'month.steps_label': 'O mês, passo a passo',
  'month.in': 'Entra',
  'month.fixed': 'Fixos',
  'month.spending': 'Gastos',
  'month.free': 'Livre agora',
  'month.connect_title': 'Conecte seu primeiro banco',
  'month.connect_text':
    'O Rahvo lê suas contas pelo open banking. Ele só lê: nunca pode movimentar dinheiro.',
  'month.connect': 'Conectar um banco',
  'month.by_hand': 'Adicionar uma conta à mão',
  'month.getting_started': 'Primeiros passos',
  'month.steps_done': '{done} de {total}',
  'month.step_bank': 'Conectar um banco',
  'month.step_bank_text': 'Chegam as suas contas e as transações dos últimos 90 dias.',
  'month.step_salary': 'Confirmar seu salário',
  'month.step_salary_text':
    'O Rahvo o encontra depois da primeira sincronização. Aí o seu mês começa no dia do pagamento, não no dia 1º.',
  'month.step_plan': 'Planejar o mês',
  'month.step_plan_text':
    'Gastos fixos, poupança e o que você costuma gastar com comida, transporte e o resto.',
  'month.step_transfers': 'Conferir as transferências',
  'month.step_transfers_text':
    'Dinheiro entre as suas próprias contas não é gasto. O Rahvo pergunta quando tem dúvida.',

  'transactions.search': 'Buscar descrição ou valor',
  'transactions.search_label': 'Buscar transações',
  'transactions.empty_title': 'Nenhuma transação ainda',
  'transactions.empty_text':
    'Elas chegam sozinhas dos seus bancos. Digitar uma é a exceção, não a rotina.',
  'transactions.preview': 'Prévia: depois de sincronizar',
  'transactions.preview_label': 'Como é uma linha de transação',
  'transactions.sample_shop': 'Supermercado',
  'transactions.sample_salary': 'Salário',
  'transactions.sample_savings': 'Para a poupança',
  'transactions.sample_checking': 'Conta corrente',
  'transactions.sample_shop_meta': 'Conta corrente · 12 dez',
  'transactions.sample_salary_meta': 'Conta corrente · 11 dez',
  'transactions.sample_transfer': 'Transferência · Corrente → Poupança',

  'review.empty_title': 'Nada para revisar',
  'review.empty_text':
    'Quando o Rahvo não tem certeza se o dinheiro passou entre duas contas suas, ele pergunta aqui. Você responde uma vez e ele aprende.',

  'accounts.total': 'Total',
  'accounts.count': '{count} contas',
  'accounts.connections': 'Conexões com bancos',
  'accounts.empty_title': 'Nenhum banco conectado',
  'accounts.empty_text':
    'Você entra no seu banco e autoriza o Rahvo a ler. A autorização dura até 180 dias; o Rahvo avisa antes de acabar.',
  'accounts.by_hand_section': 'Mantidas à mão',
  'accounts.by_hand': 'Adicionar uma conta à mão',
  'accounts.by_hand_text': 'Uma conta sua que nenhuma conexão com banco alcança',
  'accounts.preview': 'Prévia: uma conexão',
  'accounts.preview_label': 'Como é uma conexão',
  'accounts.sample_bank': 'Seu banco',
  'accounts.sample_bank_meta': '2 contas · sincronizado há 5 min',
  'accounts.sample_multi': 'Multimoeda',
  'accounts.sample_multi_meta': '3 contas · renovar até 4 jan',
  'accounts.sample_digital': 'Banco digital',
  'accounts.sample_digital_meta': '1 conta · parou em 2 dez',
  'accounts.active': 'Ativa',
  'accounts.expiring': 'Vencendo',
  'accounts.expired': 'Vencida',

  'settings.appearance': 'Aparência',
  'settings.theme': 'Tema',
  'settings.theme_system': 'Sistema',
  'settings.theme_light': 'Claro',
  'settings.theme_dark': 'Escuro',
  'settings.hide_amounts': 'Esconder valores',
  'settings.hide_amounts_text':
    'Mostra •••• até você tocar num valor. Para usar o Rahvo em público.',
  'settings.language_format': 'Idioma e formato',
  'settings.language': 'Idioma',
  'settings.currency': 'Moeda principal',
  'settings.currency_text': 'Do seu salário, quando confirmado',
  'settings.format': 'Formato de números e datas',
  'settings.security': 'Segurança',
  'settings.change_password': 'Mudar a senha',
  'settings.devices': 'Aparelhos conectados',
  'settings.server': 'Este servidor',
  'settings.users': 'Usuários',
  'settings.users_text': 'Adicionar pessoas, redefinir senhas',
  'settings.open_banking': 'Credenciais de open banking',
  'settings.open_banking_text': 'Não configuradas: necessárias para conectar um banco',
  'settings.to_do': 'A fazer',
  'settings.later': 'Ainda não nesta versão',
  'settings.later_text':
    'Isto chega numa próxima versão do Rahvo. Esta traz a entrada, as telas e os seus estados vazios.',
  'settings.version': 'Rahvo {version}',
  'settings.sign_out': 'Sair',
};
